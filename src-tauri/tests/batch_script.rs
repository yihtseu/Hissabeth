use serde_json::{Value, json};
use std::{path::Path, process::Command};

/// Runs `--engine --run script` and returns the printed report, checking the
/// exit code and that the report states the same code.
fn run(dir: &Path, script: &Path, code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_hissabeth"))
        .env("HISSABETH_DATA_DIR", dir)
        .args(["--engine", "--run"])
        .arg(script)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["exit_code"], code);
    report
}

fn write(dir: &Path, name: &str, script: &Value) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, script.to_string()).unwrap();
    path
}

fn smoke() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts/bench_smoke.json")
}

#[test]
fn headless_script_traces_exports_and_asserts_lab_readiness() {
    let dir = tempfile::tempdir().unwrap();
    let report = run(dir.path(), &smoke(), 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["outcome"], "pass");
    let results = &report["results"];
    let trace = &results[1]["result"];
    assert!(trace["balance_error"].as_f64().unwrap().abs() < 1e-12);
    assert_eq!(trace["revision"], report["revision"]);
    let ends = trace["terminations"].as_array().unwrap();
    assert_eq!(ends.iter().filter(|t| t["reason"] == "detected").count(), 2);
    let export = &results[2]["result"];
    assert_eq!(export["mime"], "image/svg+xml");
    assert!(export["content"].as_str().unwrap().contains("<svg"));
    assert_eq!(results[3]["result"]["passed"], true);
    assert_eq!(results[3]["result"]["counts"]["errors"], 0);
    let verdicts = report["verdicts"].as_array().unwrap();
    assert!(verdicts.iter().all(|v| v["status"] == "pass"));

    let saved = std::fs::read(dir.path().join("system.json")).unwrap();
    let mut bench = results[0]["result"]["bench"].clone();
    bench["elements"][1]["aperture"] = json!(0.1);
    let clipped = bench["elements"][1]["id"].clone();
    let set = json!({"command":"bench_set","args":{"bench":bench}});

    // A failing lab check without require_pass: the batch commits and the
    // exit code still reports the failure, with the issue as a verdict.
    let script = write(
        dir.path(),
        "clipped.json",
        &json!({"steps":[set, {"command":"bench_lab_check","args":{}}]}),
    );
    let failure = run(dir.path(), &script, 1);
    assert_eq!(failure["ok"], true);
    assert_eq!(failure["outcome"], "fail");
    let verdicts = failure["verdicts"].as_array().unwrap();
    assert!(
        verdicts.iter().any(|v| v["check"] == "issue"
            && v["element"] == clipped
            && v["status"] == "fail"
            && v["step"] == 1),
        "{verdicts:?}"
    );
    std::fs::write(dir.path().join("system.json"), &saved).unwrap();

    // With require_pass the step fails, the batch rolls back, and the lab
    // check report is in the failure's details.
    let script = write(
        dir.path(),
        "required.json",
        &json!({"steps":[set, {"command":"bench_lab_check","args":{"require_pass":true}}]}),
    );
    let failure = run(dir.path(), &script, 1);
    assert_eq!(failure["failed"]["index"], 1);
    assert_eq!(failure["failed"]["code"], "lab_check_failed");
    assert_eq!(failure["failed"]["details"]["passed"], false);
    assert!(failure["failed"]["details"]["input_hashes"]["physical"].is_string());
    assert!(
        failure["verdicts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["element"] == clipped && v["status"] == "fail" && v["step"] == 1)
    );
    assert_eq!(
        std::fs::read(dir.path().join("system.json")).unwrap(),
        saved
    );
}

#[test]
fn pending_inputs_are_incomplete_and_refused_input_is_unsimulatable() {
    let dir = tempfile::tempdir().unwrap();
    let report = run(dir.path(), &smoke(), 0);
    let bench = report["results"][0]["result"]["bench"].clone();
    let source = bench["sources"][0]["id"].clone();

    let mut pending = bench.clone();
    pending["pending"] = json!([{"target": source, "field": "power"}]);
    let script = write(
        dir.path(),
        "pending.json",
        &json!({"steps":[{"command":"bench_set","args":{"bench":pending}},
            {"command":"bench_lab_check","args":{}}]}),
    );
    let incomplete = run(dir.path(), &script, 3);
    assert_eq!(incomplete["outcome"], "incomplete");
    assert!(
        incomplete["verdicts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["check"] == "pending_inputs" && v["count"] == 1)
    );

    let mut invalid = bench;
    invalid["pending"] = json!([{"target": "absent", "field": "power"}]);
    let script = write(
        dir.path(),
        "invalid.json",
        &json!({"steps":[{"command":"bench_set","args":{"bench":invalid}}]}),
    );
    let refused = run(dir.path(), &script, 65);
    assert_eq!(refused["outcome"], "unsimulatable");
    assert_eq!(refused["failed"]["code"], "rejected");
    assert_eq!(refused["failed"]["index"], 0);
}

#[test]
fn malformed_scripts_are_usage_errors_with_named_fields() {
    let dir = tempfile::tempdir().unwrap();
    let usage = |script: &Path| {
        let report = run(dir.path(), script, 64);
        assert_eq!(report["outcome"], "usage_error");
        report
    };

    let missing = usage(&dir.path().join("absent.json"));
    assert_eq!(missing["error"]["code"], "unreadable_script");
    assert!(
        missing["error"]["path"]
            .as_str()
            .unwrap()
            .ends_with("absent.json")
    );

    let broken = dir.path().join("broken.json");
    std::fs::write(&broken, "{\n  \"steps\": [\n").unwrap();
    let invalid = usage(&broken);
    assert_eq!(invalid["error"]["code"], "invalid_json");
    assert_eq!(invalid["error"]["line"], 3);

    let script = write(
        dir.path(),
        "unknown.json",
        &json!({"steps":[{"command":"nope","args":{}}]}),
    );
    let unknown = usage(&script);
    assert_eq!(unknown["error"]["code"], "unknown_tool");
    assert_eq!(unknown["error"]["tool"], "nope");
    assert_eq!(unknown["error"]["step"], 0);

    let script = write(
        dir.path(),
        "range.json",
        &json!({"steps":[{"command":"bench_template","args":{"name":"polarized_beam_combiner","apply":true}},
            {"command":"bench_field","args":{"realizations":0}}]}),
    );
    let range = usage(&script);
    assert_eq!(range["failed"]["index"], 1);
    assert_eq!(range["failed"]["code"], "invalid_arguments");
    let details = &range["failed"]["details"];
    assert_eq!(details["problem"], "out_of_range");
    assert_eq!(details["path"], "arguments.realizations");
    assert_eq!(details["value"], 0);
    assert_eq!(details["minimum"], 1.0);
    assert_eq!(details["maximum"], 256.0);

    let script = write(dir.path(), "extra.json", &json!({"steps":[], "extra": 1}));
    let extra = usage(&script);
    assert_eq!(extra["error"]["code"], "invalid_arguments");
    assert_eq!(extra["error"]["problem"], "unknown_argument");
    assert_eq!(extra["error"]["path"], "arguments.extra");

    let script = write(
        dir.path(),
        "stale.json",
        &json!({"steps":[], "revision": 999_999}),
    );
    let stale = usage(&script);
    assert_eq!(stale["error"]["code"], "revision_conflict");
    assert_eq!(stale["error"]["expected"], 999_999);
    assert!(stale["error"]["current"].is_u64());

    let script = write(
        dir.path(),
        "outside.json",
        &json!({"steps":[{"command":"project_open","args":{"path":"/etc/hostname"}}]}),
    );
    let denied = usage(&script);
    assert_eq!(denied["error"]["code"], "file_access_denied");
    assert_eq!(denied["error"]["step"], 0);
    assert_eq!(denied["error"]["path"], "/etc/hostname");

    let script = write(
        dir.path(),
        "conflict.json",
        &json!({"steps":[{"command":"bench_template","args":{"name":"polarized_beam_combiner","apply":true}},
            {"command":"spot_diagram","args":{"field_index":0,"field":0.0,"sampling":{"kind":"grid","count":9}}}]}),
    );
    let conflict = usage(&script);
    assert_eq!(conflict["failed"]["code"], "invalid_arguments");
    let details = &conflict["failed"]["details"];
    assert_eq!(details["problem"], "conflicting");
    assert_eq!(details["path"], "arguments.field_index");
    assert_eq!(details["conflicts"], json!(["arguments.field"]));

    for id in ["", "!"] {
        let script = write(dir.path(), "op_id.json", &json!({"steps":[], "op_id": id}));
        let refused = usage(&script);
        assert_eq!(refused["error"]["code"], "invalid_arguments");
        assert_eq!(refused["error"]["problem"], "invalid_format");
        assert_eq!(refused["error"]["path"], "arguments.op_id");
        assert_eq!(refused["error"]["value"], id);
        assert_eq!(refused["error"]["min_length"], 1);
        assert_eq!(refused["error"]["max_length"], 128);
        assert_eq!(refused["error"]["pattern"], "^[A-Za-z0-9._:-]+$");
    }

    // A string breaking its declared format is a usage error before the
    // command runs, with the declared limits.
    let zero = "0000000000000000";
    let script = write(
        dir.path(),
        "freshness.json",
        &json!({"steps":[{"command":"bench_template","args":{"name":"polarized_beam_combiner","apply":true}},
            {"command":"result_freshness","args":{"input_hashes":
                {"physical":zero,"targets":zero,"budget":zero,"tolerances":"x"}}}]}),
    );
    let format = usage(&script);
    assert_eq!(format["failed"]["index"], 1);
    assert_eq!(format["failed"]["code"], "invalid_arguments");
    let details = &format["failed"]["details"];
    assert_eq!(details["problem"], "invalid_format");
    assert_eq!(details["path"], "arguments.input_hashes.tolerances");
    assert_eq!(details["value"], "x");
    assert_eq!(details["min_length"], 16);
    assert_eq!(details["max_length"], 16);
    assert_eq!(details["pattern"], "^[0-9a-f]{16}$");

    let output = Command::new(env!("CARGO_BIN_EXE_hissabeth"))
        .env("HISSABETH_DATA_DIR", dir.path())
        .args(["--engine", "--run"])
        .arg(smoke())
        .arg("--allow-path")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(64));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["outcome"], "usage_error");
    assert_eq!(report["error"]["code"], "invalid_option");
    assert_eq!(report["error"]["option"], "--allow-path");
    assert!(report["error"].get("value").is_none());

    let output = Command::new(env!("CARGO_BIN_EXE_hissabeth"))
        .env("HISSABETH_DATA_DIR", dir.path())
        .args(["--engine", "--run"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(64));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["error"]["code"], "missing_script");
}

#[test]
fn an_unopenable_workspace_is_an_internal_error() {
    let dir = tempfile::tempdir().unwrap();
    // The data directory is a file, so the workspace cannot be created.
    let data = dir.path().join("data");
    std::fs::write(&data, "").unwrap();
    let report = run(&data, &smoke(), 70);
    assert_eq!(report["outcome"], "internal_error");
    assert_eq!(report["error"]["code"], "workspace_unavailable");
}
