// SPDX-License-Identifier: GPL-3.0-or-later
use hissabeth_lib::service::Engine;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    prescription: Prescription,
    checks: Vec<Check>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Prescription {
    File { file: PathBuf },
    Inline { system: Value },
}

impl Prescription {
    fn upstream_path(file: &Path) -> PathBuf {
        assert!(
            !file.as_os_str().is_empty()
                && file
                    .components()
                    .all(|part| matches!(part, Component::Normal(_))),
            "Expected a path relative to reference/upstream: {file:?}"
        );
        Path::new(MANIFEST).join("../reference/upstream").join(file)
    }

    fn import_args(&self) -> Value {
        match self {
            Self::File { file } => {
                let path = Self::upstream_path(file);
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                json!({"format": "geopter", "text": text})
            }
            Self::Inline { system } => json!({"format": "hissabeth", "text": system.to_string()}),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    quantity: String,
    args: Map<String, Value>,
    expected: Expected,
    tolerance: Tolerance,
    source: String,
    xfail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Expected {
    Number(f64),
    Text(String),
    Flag(bool),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tolerance {
    class: ToleranceClass,
    abs: Option<f64>,
    rel: Option<f64>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ToleranceClass {
    Exact,
    Tight,
    Loose,
}

impl Tolerance {
    fn limit(&self, expected: &Expected) -> f64 {
        let (abs, rel) = match self.class {
            ToleranceClass::Exact => {
                assert!(self.abs.is_none() && self.rel.is_none());
                return 0.;
            }
            ToleranceClass::Tight => (1e-12, 1e-9),
            ToleranceClass::Loose => (1e-6, 1e-3),
        };
        let Expected::Number(expected) = expected else {
            panic!("Numeric tolerance requires a numeric expectation");
        };
        let (abs, rel) = (self.abs.unwrap_or(abs), self.rel.unwrap_or(rel));
        assert!(abs >= 0. && rel >= 0.);
        let limit = abs.max(rel * expected.abs());
        assert!(limit.is_finite());
        limit
    }
}

impl Check {
    fn step(&self) -> Value {
        let mut args = self.args.clone();
        let command = match self.quantity.as_str() {
            "ray_image_y" => "trace_ray",
            "spot_blocked" => "spot_diagram",
            "geometric_mtf" => {
                args.remove("frequency");
                "geometric_mtf"
            }
            "network_power" | "hom_coincidence" | "classical_passed" => {
                for key in ["input", "output", "inputs", "outputs"] {
                    args.remove(key);
                }
                "bench_network"
            }
            _ => "paraxial",
        };
        json!({"command": command, "args": args})
    }

    fn mtf_sample<'a>(&self, frequencies: &Value, values: &'a Value) -> Option<&'a Value> {
        let target = self.args.get("frequency")?.as_f64()?;
        let index = frequencies
            .as_array()?
            .iter()
            .position(|frequency| frequency.as_f64() == Some(target))?;
        values.get(index)
    }

    fn actual(&self, result: &Value) -> Option<Value> {
        match self.quantity.as_str() {
            "ray_image_y" => result.get("points")?.as_array()?.last()?.get(1).cloned(),
            "spot_blocked" => result.get("blocked").cloned(),
            "geometric_mtf" => self
                .mtf_sample(&result["frequencies"], &result["mtf"])
                .cloned(),
            "network_power" => {
                let t = self.entry(result, "output", "input")?;
                Some(json!(t.0 * t.0 + t.1 * t.1))
            }
            "hom_coincidence" => {
                // |T_ca·T_db + T_cb·T_da|²: the permanent of the 2×2 submatrix,
                // the coincidence probability of one photon in each input.
                let pick = |key: &str| -> Option<[String; 2]> {
                    let v = self.args.get(key)?.as_array()?;
                    Some([v.first()?.as_str()?.into(), v.get(1)?.as_str()?.into()])
                };
                let ([a, b], [c, d]) = (pick("inputs")?, pick("outputs")?);
                let t = |o: &str, i: &str| Self::matrix_entry(result, o, i);
                let mul =
                    |x: (f64, f64), y: (f64, f64)| (x.0 * y.0 - x.1 * y.1, x.0 * y.1 + x.1 * y.0);
                let (p, q) = (mul(t(&c, &a)?, t(&d, &b)?), mul(t(&c, &b)?, t(&d, &a)?));
                let (re, im) = (p.0 + q.0, p.1 + q.1);
                Some(json!(re * re + im * im))
            }
            "classical_passed" => result.get("classical")?.get("passed").cloned(),
            key => result.get(key).cloned(),
        }
    }

    fn entry(&self, result: &Value, output: &str, input: &str) -> Option<(f64, f64)> {
        Self::matrix_entry(
            result,
            self.args.get(output)?.as_str()?,
            self.args.get(input)?.as_str()?,
        )
    }

    /// T[output][input] of a bench_network result as (re, im).
    fn matrix_entry(result: &Value, output: &str, input: &str) -> Option<(f64, f64)> {
        let network = result.get("network")?;
        let index = |list: &str, id: &str| {
            network[list]
                .as_array()?
                .iter()
                .position(|item| item["id"] == id)
        };
        let entry = &network["matrix"][index("outputs", output)?][index("inputs", input)?];
        Some((entry[0].as_f64()?, entry[1].as_f64()?))
    }

    fn matches(&self, actual: &Value, limit: f64) -> Option<bool> {
        match &self.expected {
            Expected::Text(expected) => Some(actual.as_str()? == expected),
            Expected::Flag(expected) => Some(actual.as_bool()? == *expected),
            Expected::Number(expected) => Some((actual.as_f64()? - expected).abs() <= limit),
        }
    }
}

fn cases() -> Vec<Case> {
    let dir = Path::new(MANIFEST).join("tests/oracle/cases");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "No oracle cases");
    paths
        .into_iter()
        .map(|path| {
            let case: Case = serde_json::from_slice(&fs::read(&path).unwrap())
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            assert!(!case.checks.is_empty(), "{} has no checks", case.name);
            case
        })
        .collect()
}

fn run_corpus(mut execute: impl FnMut(Value) -> Result<Value, String>) {
    let cases = cases();
    let total: usize = cases.iter().map(|case| case.checks.len()).sum();
    let (mut passed, mut xfailed) = (0, 0);
    for case in &cases {
        let mut steps =
            vec![json!({"command": "project_import", "args": case.prescription.import_args()})];
        let indices: Vec<_> = case
            .checks
            .iter()
            .map(|check| {
                let step = check.step();
                steps
                    .iter()
                    .position(|existing| *existing == step)
                    .unwrap_or_else(|| {
                        steps.push(step);
                        steps.len() - 1
                    })
            })
            .collect();
        let report = match execute(json!({"steps": steps})) {
            Ok(report) if report["ok"] == true => report,
            Ok(report) => {
                eprintln!("FAIL {}: {}", case.name, report["failed"]);
                continue;
            }
            Err(error) => {
                eprintln!("FAIL {}: {error}", case.name);
                continue;
            }
        };
        for (check, index) in case.checks.iter().zip(indices) {
            let label = format!(
                "{} / {} {} ({})",
                case.name,
                check.quantity,
                Value::Object(check.args.clone()),
                check.source
            );
            let limit = check.tolerance.limit(&check.expected);
            let result = &report["results"][index]["result"];
            let actual = check.actual(result).unwrap_or(Value::Null);
            match (check.matches(&actual, limit), &check.xfail) {
                (Some(true), None) => passed += 1,
                (Some(true), Some(reason)) => eprintln!("XPASS {label}: {reason}"),
                (Some(false), Some(reason)) => {
                    xfailed += 1;
                    eprintln!(
                        "XFAIL {label}: {reason} (got {actual}, expected {:?}, tolerance {limit})",
                        check.expected
                    );
                }
                _ => eprintln!(
                    "FAIL {label}: got {actual}, expected {:?}, tolerance {limit}",
                    check.expected
                ),
            }
        }
    }
    let failed = total - passed - xfailed;
    println!(
        "Oracle: {passed}/{total} passed across {} cases ({xfailed} xfail, {failed} failed)",
        cases.len()
    );
    assert_eq!(failed, 0, "{failed} unexpected oracle failures");
}

/// Installs the vendor catalogs that ship with the Geopter checkout into a
/// fresh data directory, the way the Glass Catalogs window records an import,
/// so the corpus reads the same glass data as the Geopter reference values.
fn install_upstream_catalogs(data_dir: &Path) {
    let source = Path::new(MANIFEST).join("../reference/upstream/data/AGF");
    let glass = data_dir.join("glass");
    fs::create_dir_all(&glass).unwrap();
    let mut catalogs = Map::new();
    for entry in
        fs::read_dir(&source).unwrap_or_else(|error| panic!("{}: {error}", source.display()))
    {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(catalog) = name
            .rsplit_once('.')
            .filter(|(_, ext)| ext.eq_ignore_ascii_case("agf"))
            .map(|(stem, _)| stem.to_uppercase())
        else {
            continue;
        };
        if hissabeth_lib::service::glass_catalogs::vendor(&catalog).is_err() {
            continue;
        }
        fs::copy(&path, glass.join(format!("{catalog}.agf"))).unwrap();
        catalogs.insert(
            catalog,
            json!({"origin": {"file": {"name": name}}, "installed_at": 0, "glasses": 0}),
        );
    }
    assert!(
        !catalogs.is_empty(),
        "No vendor AGF in {}",
        source.display()
    );
    fs::write(
        glass.join("catalogs.json"),
        json!({"dismissed": true, "catalogs": catalogs}).to_string(),
    )
    .unwrap();
}

#[test]
fn oracle_in_process() {
    let dir = tempfile::tempdir().unwrap();
    install_upstream_catalogs(dir.path());
    hissabeth_lib::service::glass_catalogs::reload(dir.path()).unwrap();
    let mut engine = Engine::open(dir.path().join("system.json")).unwrap();
    run_corpus(|batch| engine.call("batch", batch));
}

#[test]
#[ignore = "run the same corpus through the headless executable"]
fn oracle_headless() {
    let dir = tempfile::tempdir().unwrap();
    install_upstream_catalogs(dir.path());
    let script = dir.path().join("oracle.json");
    run_corpus(|batch| {
        fs::write(&script, batch.to_string()).map_err(|error| error.to_string())?;
        let output = Command::new(env!("CARGO_BIN_EXE_hissabeth"))
            .args(["--engine", "--run"])
            .arg(&script)
            .env("HISSABETH_DATA_DIR", dir.path())
            .output()
            .map_err(|error| error.to_string())?;
        // 0-3: the batch ran (a lab check verdict sets the code); the
        // corpus compares the report itself.
        if !matches!(output.status.code(), Some(0..=3)) {
            return Err(format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
    });
}
