//! Result freshness. Every bench report and artifact records content hashes
//! of what it was computed from, split four ways, so a later query can say
//! whether the result still matches the project and, if not, whether the
//! physical inputs, the assertion targets, the computation budget or the
//! engine's numerical tolerances changed.
use super::*;
use crate::optics::{
    epsilon::{TOLERANCES, Tolerances},
    material,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Content hashes (16 hex digits each) of a result's inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Inputs {
    /// The bench without its targets and budget (elements, sources,
    /// connections, stages, layout, notes and pending inputs), the optical
    /// prescription it borrows lenses, glasses and media from, and the
    /// installed catalog glasses either names.
    #[schemars(length(min = 16, max = 16), pattern(r"^[0-9a-f]{16}$"))]
    physical: String,
    /// Saved assertions and relay checks.
    #[schemars(length(min = 16, max = 16), pattern(r"^[0-9a-f]{16}$"))]
    targets: String,
    /// Trace limits (`max_interactions`, `min_power`) and the alignment
    /// recovery study.
    #[schemars(length(min = 16, max = 16), pattern(r"^[0-9a-f]{16}$"))]
    budget: String,
    /// The engine's numerical tolerances and decision thresholds
    /// (`optics::epsilon::TOLERANCES`). Results recorded before this part
    /// existed omit it and compare as changed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(length(min = 16, max = 16), pattern(r"^[0-9a-f]{16}$"))]
    tolerances: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum Part {
    Physical,
    Targets,
    Budget,
    Tolerances,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Freshness {
    /// True when every recorded hash matches the bench compared against.
    current: bool,
    /// Which parts differ, in the order physical, targets, budget, tolerances.
    changed: Vec<Part>,
    /// The workspace revision compared against.
    revision: u64,
    /// False when compared against a supplied draft.
    saved: bool,
    /// The hashes of the bench compared against.
    input_hashes: Inputs,
}

fn digest(tag: &str, value: impl Serialize) -> Result<String, String> {
    let value = serde_json::to_value(value).map_err(|e| e.to_string())?;
    Ok(ops::request(tag, &value)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The hash of a tolerance set: every field by name and value, so changing
/// any threshold, or adding or renaming one, changes it.
fn tolerances_hash(tolerances: &Tolerances) -> Result<String, String> {
    digest("tolerances", tolerances)
}

impl Inputs {
    fn check(&self) -> Result<(), String> {
        for (name, hash) in [
            ("physical", &self.physical),
            ("targets", &self.targets),
            ("budget", &self.budget),
            ("tolerances", &self.tolerances),
        ] {
            if name == "tolerances" && hash.is_empty() {
                continue;
            }
            if hash.len() != 16 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return Err(format!(
                    "Invalid arguments.input_hashes.{name}: expected 16 lower-case hex digits"
                ));
            }
        }
        Ok(())
    }
}

/// The installed catalog glasses that strings in `value` resolve to, keyed by
/// the string, with ambiguous names marked, so installing, replacing or
/// removing a catalog glass the bench or prescription names changes the
/// physical hash while unrelated catalogs leave it alone.
fn catalog_glasses(
    value: &Value,
    library: &material::Library,
    found: &mut BTreeMap<String, Value>,
) -> Result<(), String> {
    match value {
        Value::String(name) if !found.contains_key(name) => match library.find(name) {
            Ok(glass) => {
                let glass = serde_json::to_value(glass).map_err(|e| e.to_string())?;
                found.insert(name.clone(), glass);
            }
            Err(e) if e.starts_with("Ambiguous") => {
                found.insert(name.clone(), Value::from("ambiguous"));
            }
            Err(_) => {}
        },
        Value::Array(items) => {
            for item in items {
                catalog_glasses(item, library, found)?;
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                catalog_glasses(item, library, found)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The glass library a computation reads, held from before it starts so its
/// result is stamped with exactly the catalog glasses it used.
pub(super) struct Glasses(Arc<material::Library>);

impl Glasses {
    pub(super) fn now() -> Self {
        Self(material::library())
    }

    /// Fails when catalogs were installed or removed since `now`, so the
    /// computation may have read other glasses than the ones stamped. The
    /// held library keeps its address, so a replacement always differs.
    pub(super) fn unchanged(&self) -> Result<(), String> {
        self.unchanged_from(&material::library())
    }

    fn unchanged_from(&self, current: &Arc<material::Library>) -> Result<(), String> {
        if Arc::ptr_eq(&self.0, current) {
            Ok(())
        } else {
            Err("Glass catalogs changed while computing; run it again".into())
        }
    }
}

pub(super) fn stamp(
    bench: &bench::Bench,
    system: &System,
    glasses: &Glasses,
) -> Result<Inputs, String> {
    let mut physical = bench.clone();
    physical.assertions.clear();
    physical.relays.clear();
    physical.max_interactions = 0;
    physical.min_power = 0.;
    physical.recovery = None;
    let mut prescription = system.clone();
    prescription.bench = None;
    let inputs = serde_json::to_value((&physical, &prescription)).map_err(|e| e.to_string())?;
    let mut found = BTreeMap::new();
    catalog_glasses(&inputs, &glasses.0, &mut found)?;
    Ok(Inputs {
        physical: digest("physical", (&inputs, &found))?,
        targets: digest("targets", (&bench.assertions, &bench.relays))?,
        budget: digest(
            "budget",
            (bench.max_interactions, bench.min_power, &bench.recovery),
        )?,
        tolerances: tolerances_hash(&TOLERANCES)?,
    })
}

pub(super) fn compare(
    recorded: &Inputs,
    bench: &bench::Bench,
    system: &System,
    revision: u64,
    saved: bool,
) -> Result<Freshness, String> {
    recorded.check()?;
    let inputs = stamp(bench, system, &Glasses::now())?;
    let changed: Vec<Part> = [
        (Part::Physical, recorded.physical != inputs.physical),
        (Part::Targets, recorded.targets != inputs.targets),
        (Part::Budget, recorded.budget != inputs.budget),
        (Part::Tolerances, recorded.tolerances != inputs.tolerances),
    ]
    .into_iter()
    .filter_map(|(part, differs)| differs.then_some(part))
    .collect();
    Ok(Freshness {
        current: changed.is_empty(),
        changed,
        revision,
        saved,
        input_hashes: inputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench() -> bench::Bench {
        bench_lab::template("delay_line").unwrap()
    }

    #[test]
    fn each_kind_of_change_is_attributed_to_its_part() {
        let system = System::default();
        let base = bench();
        let recorded = stamp(&base, &system, &Glasses::now()).unwrap();
        assert_eq!(recorded.physical.len(), 16);
        let fresh = compare(&recorded, &base, &system, 1, true).unwrap();
        assert!(fresh.current && fresh.changed.is_empty());

        let mut moved = base.clone();
        moved.elements[0].position[0] += 1.;
        assert_eq!(
            compare(&recorded, &moved, &system, 2, true)
                .unwrap()
                .changed,
            [Part::Physical]
        );
        let mut budget = base.clone();
        budget.max_interactions += 1;
        assert_eq!(
            compare(&recorded, &budget, &system, 2, true)
                .unwrap()
                .changed,
            [Part::Budget]
        );
        let mut lens = system.clone();
        lens.name = "renamed".into();
        lens.temperature += 5.;
        assert_eq!(
            compare(&recorded, &base, &lens, 2, true).unwrap().changed,
            [Part::Physical]
        );
        let mut targets = base.clone();
        targets.assertions[0].target += 1.;
        assert_eq!(
            compare(&recorded, &targets, &system, 3, true)
                .unwrap()
                .changed,
            [Part::Targets]
        );
        // Several changes are all named, in order.
        let mut all = moved.clone();
        all.assertions = targets.assertions.clone();
        all.min_power *= 2.;
        let fresh = compare(&recorded, &all, &system, 4, false).unwrap();
        assert!(!fresh.current && !fresh.saved);
        assert_eq!(fresh.changed, [Part::Physical, Part::Targets, Part::Budget]);
    }

    #[test]
    fn named_catalog_glasses_are_physical_inputs() {
        let catalog = |glass: material::Glass| {
            material::Library::build(&[material::ParsedCatalog {
                catalog: glass.catalog.clone(),
                glasses: vec![glass],
                warnings: vec![],
            }])
        };
        let glass = material::library().glasses[0].clone();
        let value = serde_json::json!({"material": glass.key(), "id": "not a glass"});
        let found = |library: &material::Library| {
            let mut found = BTreeMap::new();
            catalog_glasses(&value, library, &mut found).unwrap();
            found
        };
        let installed = found(&catalog(glass.clone()));
        assert_eq!(installed.len(), 1);
        assert_eq!(
            installed[&glass.key()],
            serde_json::to_value(&glass).unwrap()
        );
        // The same name reinstalled with other dispersion data differs.
        let mut reinstalled = glass.clone();
        reinstalled.nd += 0.01;
        assert_ne!(found(&catalog(reinstalled)), installed);
        // A catalog the strings do not name leaves the result alone.
        let mut unrelated = glass.clone();
        unrelated.name.push_str("_OTHER");
        assert!(found(&catalog(unrelated)).is_empty());
    }

    #[test]
    fn results_are_stamped_with_the_glasses_they_read() {
        let system = System::default();
        let mut base = bench();
        // Name a catalog glass so the library matters to the physical hash.
        let glass = material::library().glasses[0].clone();
        base.name = glass.key();
        let held = Glasses::now();
        let mut other = glass.clone();
        other.nd += 0.01;
        let replaced = Glasses(Arc::new(material::Library::build(&[
            material::ParsedCatalog {
                catalog: other.catalog.clone(),
                glasses: vec![other],
                warnings: vec![],
            },
        ])));
        // The stamp hashes the held library, not whatever is installed later.
        assert_ne!(
            stamp(&base, &system, &held).unwrap().physical,
            stamp(&base, &system, &replaced).unwrap().physical
        );
        assert!(held.unchanged_from(&held.0.clone()).is_ok());
        // A catalog installed during the computation fails it, even when the
        // new library has the same glasses.
        let reinstalled = Arc::new(material::Library::build(&material::test_catalogs()));
        assert!(
            held.unchanged_from(&reinstalled)
                .unwrap_err()
                .contains("changed while computing")
        );
    }

    #[test]
    fn the_tolerances_are_an_input_of_their_own() {
        let system = System::default();
        let base = bench();
        let recorded = stamp(&base, &system, &Glasses::now()).unwrap();
        assert_eq!(recorded.tolerances.len(), 16);
        assert_eq!(recorded.tolerances, tolerances_hash(&TOLERANCES).unwrap());
        // Stable across calls, and moved by any single threshold.
        assert_eq!(
            stamp(&base, &system, &Glasses::now()).unwrap().tolerances,
            recorded.tolerances
        );
        let mut looser = TOLERANCES;
        looser.network.same_mode *= 10.;
        assert_ne!(tolerances_hash(&looser).unwrap(), recorded.tolerances);
        let mut drawing = TOLERANCES;
        drawing.drawing.crease_deg += 1.;
        assert_ne!(tolerances_hash(&drawing).unwrap(), recorded.tolerances);

        // A result computed under other tolerances is stale on that part only.
        let mut other = recorded.clone();
        other.tolerances = tolerances_hash(&looser).unwrap();
        let fresh = compare(&other, &base, &system, 1, true).unwrap();
        assert_eq!(fresh.changed, [Part::Tolerances]);
        assert_eq!(fresh.input_hashes, recorded);
        // So is a result recorded before tolerances were hashed.
        let old: Inputs = serde_json::from_value(serde_json::json!({
            "physical": recorded.physical,
            "targets": recorded.targets,
            "budget": recorded.budget,
        }))
        .unwrap();
        assert_eq!(
            compare(&old, &base, &system, 1, true).unwrap().changed,
            [Part::Tolerances]
        );
    }

    #[test]
    fn malformed_hashes_are_refused() {
        let system = System::default();
        let base = bench();
        let good = stamp(&base, &system, &Glasses::now()).unwrap();
        for bad in [
            "x",
            "0123456789ABCDEF",
            "0123456789abcdeg",
            "0123456789abcdef0",
        ] {
            let mut inputs = good.clone();
            inputs.budget = bad.into();
            assert!(
                compare(&inputs, &base, &system, 1, true)
                    .unwrap_err()
                    .contains("input_hashes.budget")
            );
            let mut inputs = good.clone();
            inputs.tolerances = bad.into();
            assert!(
                compare(&inputs, &base, &system, 1, true)
                    .unwrap_err()
                    .contains("input_hashes.tolerances")
            );
        }
    }
}
