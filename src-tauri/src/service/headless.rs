//! Headless runs: `hissabeth --engine --run script.json` runs a batch script
//! and exits by its result, so CI branches on the exit code and reads the
//! facts from named fields of the printed report, never from sentences.
//!
//! | code | outcome         | meaning                                              |
//! |------|-----------------|------------------------------------------------------|
//! | 0    | `pass`          | every step ran and every lab check passed            |
//! | 1    | `fail`          | an assertion, relay check or lab issue failed        |
//! | 2    | `indeterminate` | nothing failed, but an assertion could not be decided |
//! | 3    | `incomplete`    | nothing failed, but a value was not computed: an unreachable assertion or relay, a truncated trace, a pending input |
//! | 64   | `usage_error`   | the script or a step is malformed: missing or unreadable script, invalid JSON, unknown tool, invalid arguments, stale revision, file outside the scope |
//! | 65   | `unsimulatable` | a step refused its input or could not compute it      |
//! | 70   | `internal_error`| the workspace could not be opened                     |
//!
//! A failing lab check outranks an incomplete one, which outranks an
//! indeterminate one: an exit of 2 means every check that could be computed
//! passed and only basis limits remain.
use super::*;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    Indeterminate,
    Incomplete,
    Fail,
    Unsimulatable,
    UsageError,
    InternalError,
}

impl Outcome {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Indeterminate => 2,
            Self::Incomplete => 3,
            Self::UsageError => 64,
            Self::Unsimulatable => 65,
            Self::InternalError => 70,
        }
    }

    /// The outcome of a failed step or batch, by its error code.
    fn of_error(code: ErrorCode) -> Self {
        match code {
            ErrorCode::UnknownTool
            | ErrorCode::NotInBatch
            | ErrorCode::InvalidArguments
            | ErrorCode::RevisionConflict
            | ErrorCode::FileAccessDenied => Self::UsageError,
            ErrorCode::LabCheckFailed => Self::Fail,
            ErrorCode::Rejected => Self::Unsimulatable,
        }
    }
}

/// Verdict status of one check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pass,
    Fail,
    Indeterminate,
    Incomplete,
}

impl Status {
    fn outcome(self) -> Outcome {
        match self {
            Self::Pass => Outcome::Pass,
            Self::Fail => Outcome::Fail,
            Self::Indeterminate => Outcome::Indeterminate,
            Self::Incomplete => Outcome::Incomplete,
        }
    }
}

/// Codes of lab issues that the assertion and relay verdicts already carry.
const COVERED: [&str; 4] = [
    "assertion_failed",
    "assertion_unreachable",
    "relay_check",
    "relay_pupil",
];

/// One verdict per assertion, relay check, unresolved relay pupil, error or
/// truncation issue, and pending inputs, of the lab check `report` at `step`.
fn verdicts(step: usize, report: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    let mut push = |status: Status, fields: Value| {
        let mut verdict = json!({ "step": step, "status": status });
        if let (Some(verdict), Value::Object(fields)) = (verdict.as_object_mut(), fields) {
            verdict.extend(fields.into_iter().filter(|(_, v)| !v.is_null()));
        }
        found.push(verdict);
    };
    for a in report["assertions"].as_array().into_iter().flatten() {
        let status = match a["status"].as_str() {
            Some("pass") => Status::Pass,
            Some("fail") => Status::Fail,
            Some("indeterminate") => Status::Indeterminate,
            _ => Status::Incomplete,
        };
        push(
            status,
            json!({
                "check": "assertion",
                "id": a["assertion"],
                "kind": a["kind"],
                "assertion_status": a["status"],
                "branches": a["branches"],
                "at": a["at"],
                "value": a["value"],
                "unit": a["unit"],
                "target": a["target"],
                "tolerance": a["tolerance"],
                "allowed_range": a["allowed_range"],
                "residual": a["residual"],
                "break": a["break"],
            }),
        );
    }
    for relay in report["relays"].as_array().into_iter().flatten() {
        let checks = relay["checks"].as_array().map_or(&[][..], Vec::as_slice);
        for c in checks {
            let status = if c["passed"] == true {
                Status::Pass
            } else if c["value"].is_null() {
                Status::Incomplete
            } else {
                Status::Fail
            };
            push(
                status,
                json!({
                    "check": "relay_check",
                    "id": relay["id"],
                    "branch": relay["branch"],
                    "kind": c["kind"],
                    "value": c["value"],
                    "unit": c["unit"],
                    "target": c["target"],
                    "tolerance": c["tolerance"],
                    "allowed_range": c["allowed_range"],
                    "residual": c["residual"],
                    "break": c["break"],
                }),
            );
        }
        // The lab check fails a relay whose pupil cannot be resolved even
        // when its matrix checks pass.
        if !relay["break"].is_null() && checks.iter().all(|c| c["break"].is_null()) {
            push(
                Status::Incomplete,
                json!({
                    "check": "relay_pupil",
                    "id": relay["id"],
                    "branch": relay["branch"],
                    "break": relay["break"],
                }),
            );
        }
    }
    for issue in report["issues"].as_array().into_iter().flatten() {
        let code = issue["code"].as_str().unwrap_or_default();
        let status = match (issue["severity"].as_str(), code) {
            (_, "truncated") => Status::Incomplete,
            (Some("error"), code) if !COVERED.contains(&code) => Status::Fail,
            _ => continue,
        };
        push(
            status,
            json!({
                "check": "issue",
                "code": code,
                "element": issue["element_id"],
                "branch": issue["branch"],
            }),
        );
    }
    if let Some(count) = report["pending"].as_u64().filter(|&n| n > 0) {
        push(
            Status::Incomplete,
            json!({ "check": "pending_inputs", "count": count }),
        );
    }
    found
}

/// The overall outcome of verdicts: fail, then incomplete, then indeterminate.
fn judge(verdicts: &[Value]) -> Outcome {
    let rank = |status: &Value| match status.as_str() {
        Some("fail") => Status::Fail,
        Some("incomplete") => Status::Incomplete,
        Some("indeterminate") => Status::Indeterminate,
        _ => Status::Pass,
    };
    [Status::Fail, Status::Incomplete, Status::Indeterminate]
        .into_iter()
        .find(|s| verdicts.iter().any(|v| rank(&v["status"]) == *s))
        .unwrap_or(Status::Pass)
        .outcome()
}

/// A report for a run stopped before or outside the batch.
fn refused(outcome: Outcome, code: &str, message: String, fields: Value) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let (Some(error), Value::Object(fields)) = (error.as_object_mut(), fields) {
        error.extend(fields);
    }
    json!({
        "ok": false,
        "outcome": outcome,
        "exit_code": outcome.exit_code(),
        "error": error,
    })
}

fn tool_refused(error: ToolError) -> Value {
    let code = serde_json::to_value(error.code).unwrap_or_default();
    refused(
        Outcome::of_error(error.code),
        code.as_str().unwrap_or_default(),
        error.message,
        error.details,
    )
}

/// Reads and parses the script at `path`, or the usage-error report.
fn script(path: Option<&Path>) -> Result<Value, Value> {
    let Some(path) = path else {
        return Err(refused(
            Outcome::UsageError,
            "missing_script",
            "--run requires a script path".into(),
            Value::Null,
        ));
    };
    let shown = path.to_string_lossy();
    let bytes = std::fs::read(path).map_err(|e| {
        refused(
            Outcome::UsageError,
            "unreadable_script",
            format!("{shown}: {e}"),
            json!({ "path": shown, "os_error": e.to_string() }),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|e| {
        refused(
            Outcome::UsageError,
            "invalid_json",
            format!("{shown}: {e}"),
            json!({ "path": shown, "line": e.line(), "column": e.column() }),
        )
    })
}

/// Runs the batch script at `path` in the workspace `open` returns, with its
/// file paths held to `scope`. Returns the report to print and the exit code.
pub fn run(
    path: Option<&Path>,
    scope: Result<Scope, OptionError>,
    open: impl FnOnce() -> Result<Workspace, String>,
) -> (Value, i32) {
    let report = match scope {
        Ok(scope) => run_report(path, &scope, open),
        Err(error) => refused(
            Outcome::UsageError,
            "invalid_option",
            error.to_string(),
            serde_json::to_value(error).unwrap_or_default(),
        ),
    };
    let code = report["exit_code"].as_i64().unwrap_or(70) as i32;
    (report, code)
}

fn run_report(
    path: Option<&Path>,
    scope: &Scope,
    open: impl FnOnce() -> Result<Workspace, String>,
) -> Value {
    let args = match script(path) {
        Ok(args) => args,
        Err(report) => return report,
    };
    if let Err(error) = registry::check_args("batch", &args) {
        return tool_refused(error);
    }
    let mut workspace = match open() {
        Ok(workspace) => workspace,
        Err(error) => {
            return refused(
                Outcome::InternalError,
                "workspace_unavailable",
                error,
                Value::Null,
            );
        }
    };
    let mut report = match workspace.call_checked(scope, "batch", args) {
        Ok(report) => report,
        Err(error) => return tool_refused(error),
    };
    let mut verdicts_found = Vec::new();
    for step in report["results"].as_array().into_iter().flatten() {
        let index = step["index"].as_u64().unwrap_or_default() as usize;
        if step["ok"] == true && step["command"] == "bench_lab_check" {
            verdicts_found.extend(verdicts(index, &step["result"]));
        } else if step["code"] == "lab_check_failed" {
            verdicts_found.extend(verdicts(index, &step["details"]));
        }
    }
    let mut outcome = judge(&verdicts_found);
    if let Some(code) = report["failed"]["code"].as_str() {
        let failure = match code {
            // `passed` is false, so some verdict is not a pass.
            "lab_check_failed" => outcome.max(Outcome::Indeterminate),
            "unknown_tool" | "not_in_batch" | "invalid_arguments" | "revision_conflict"
            | "file_access_denied" => Outcome::UsageError,
            _ => Outcome::Unsimulatable,
        };
        outcome = outcome.max(failure);
    }
    if let Some(map) = report.as_object_mut() {
        map.insert("outcome".into(), json!(outcome));
        map.insert("exit_code".into(), json!(outcome.exit_code()));
        map.insert("verdicts".into(), Value::Array(verdicts_found));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(assertions: Value, issues: Value, pending: u64) -> Value {
        json!({"assertions": assertions, "issues": issues, "pending": pending, "relays": []})
    }

    #[test]
    fn verdicts_rank_fail_over_incomplete_over_indeterminate() {
        let pass = json!({"assertion":"a","status":"pass","unit":"mm","target":0.0,
            "tolerance":0.1,"allowed_range":[-0.1,0.1],"residual":0.01,"value":0.01});
        let undecided = json!({"assertion":"b","status":"indeterminate"});
        let unreachable = json!({"assertion":"c","status":"unreachable","residual":null,
            "break":{"element":"M1","port":"in","reason":"clipped"}});
        let fail = json!({"assertion":"d","status":"fail","residual":0.5});
        let judged = |a: Value, i: Value, p| judge(&verdicts(0, &lab(a, i, p)));
        assert_eq!(judged(json!([pass]), json!([]), 0), Outcome::Pass);
        assert_eq!(
            judged(json!([pass, undecided]), json!([]), 0),
            Outcome::Indeterminate
        );
        assert_eq!(
            judged(json!([undecided, unreachable]), json!([]), 0),
            Outcome::Incomplete
        );
        assert_eq!(
            judged(json!([undecided, unreachable, fail]), json!([]), 0),
            Outcome::Fail
        );
        assert_eq!(
            judged(json!([pass]), json!([]), 2),
            Outcome::Incomplete,
            "pending inputs"
        );
        // Truncation is incomplete; an uncovered error issue fails; covered
        // codes and other warnings add no verdict of their own.
        let truncated = json!([{"severity":"warning","code":"truncated","element_id":"M2"}]);
        assert_eq!(judged(json!([]), truncated, 0), Outcome::Incomplete);
        let clipped = json!([{"severity":"error","code":"clipped","element_id":"L1"},
            {"severity":"error","code":"assertion_failed"},
            {"severity":"warning","code":"escaped"}]);
        let found = verdicts(3, &lab(json!([]), clipped, 0));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["check"], "issue");
        assert_eq!(found[0]["code"], "clipped");
        assert_eq!(found[0]["element"], "L1");
        assert_eq!(found[0]["step"], 3);
        assert_eq!(found[0]["status"], "fail");
        assert!(found[0].get("branch").is_none(), "null fields are left out");
    }

    #[test]
    fn relay_checks_are_judged_by_value_and_break() {
        let report = json!({"assertions": [], "issues": [], "pending": 0, "relays": [
            {"id":"r","branch":"main","break":null,"checks":[
                {"kind":"conjugate","value":0.0,"unit":"mm","target":0.0,"tolerance":0.1,
                 "allowed_range":[-0.1,0.1],"residual":0.0,"passed":true},
                {"kind":"magnification","value":-2.0,"unit":"ratio","target":-1.0,"tolerance":0.1,
                 "allowed_range":[-1.1,-0.9],"residual":-1.0,"passed":false}]},
            {"id":"s","branch":"side","break":{"element":"L2","port":"in","reason":"pupil"},
             "checks":[{"kind":"afocal","value":0.0,"unit":"per_mm","target":0.0,
                 "tolerance":0.01,"allowed_range":[-0.01,0.01],"residual":0.0,"passed":true}]},
            {"id":"t","branch":"far","break":{"element":"L3","port":"in","reason":"blocked"},
             "checks":[{"kind":"afocal","value":null,"unit":"per_mm","target":0.0,"tolerance":0.01,
                 "allowed_range":[-0.01,0.01],"residual":null,"passed":false,
                 "break":{"element":"L3","port":"in","reason":"blocked"}}]}]});
        let found = verdicts(1, &report);
        let statuses: Vec<_> = found
            .iter()
            .map(|v| (v["check"].as_str().unwrap(), v["status"].as_str().unwrap()))
            .collect();
        assert_eq!(
            statuses,
            [
                ("relay_check", "pass"),
                ("relay_check", "fail"),
                ("relay_check", "pass"),
                ("relay_pupil", "incomplete"),
                ("relay_check", "incomplete"),
            ]
        );
        assert_eq!(found[1]["unit"], "ratio");
        assert_eq!(found[1]["allowed_range"], json!([-1.1, -0.9]));
        assert_eq!(found[1]["value"], -2.0);
        assert_eq!(found[3]["break"]["element"], "L2");
        assert_eq!(judge(&found), Outcome::Fail);
    }

    #[test]
    fn exit_codes_are_fixed() {
        for (outcome, code) in [
            (Outcome::Pass, 0),
            (Outcome::Fail, 1),
            (Outcome::Indeterminate, 2),
            (Outcome::Incomplete, 3),
            (Outcome::UsageError, 64),
            (Outcome::Unsimulatable, 65),
            (Outcome::InternalError, 70),
        ] {
            assert_eq!(outcome.exit_code(), code);
        }
    }

    fn snake(name: &str) -> String {
        let mut out = String::new();
        for c in name.chars() {
            if c.is_ascii_uppercase() {
                if !out.is_empty() {
                    out.push('_');
                }
                out.push(c.to_ascii_lowercase());
            } else {
                out.push(c);
            }
        }
        out
    }

    /// Every `…` span in `text`.
    fn backticks(text: &str) -> Vec<&str> {
        let mut spans = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else { break };
            spans.push(&after[..close]);
            rest = &after[close + 1..];
        }
        spans
    }

    /// Rows of a Markdown table as (`| code | `name` |`) pairs: leading
    /// integer cell plus the first backticked word in the row.
    fn code_table(doc: &str) -> std::collections::BTreeSet<(i32, String)> {
        doc.lines()
            .filter_map(|line| {
                let line = line.trim();
                if !line.starts_with('|') {
                    return None;
                }
                let mut cells = line.split('|').map(str::trim).skip(1);
                let code: i32 = cells.next()?.parse().ok()?;
                let name = backticks(cells.next()?).into_iter().next()?.to_string();
                Some((code, name))
            })
            .collect()
    }

    #[test]
    fn exit_table_matches_outcome_and_published_page() {
        // The module rustdoc table is the in-code statement of the contract.
        let source = include_str!("headless.rs");
        let rustdoc: String = source
            .lines()
            .take_while(|line| line.starts_with("//!"))
            .map(|line| line.trim_start_matches("//!"))
            .collect::<Vec<_>>()
            .join("\n");
        let documented_in_code = code_table(&rustdoc);
        assert!(
            !documented_in_code.is_empty(),
            "rustdoc exit table not parsed"
        );

        // And it must equal the match arms of `exit_code`.
        let arms: std::collections::BTreeSet<(i32, String)> = {
            let start = source.find("pub fn exit_code").unwrap();
            source[start..]
                .lines()
                .filter_map(|line| {
                    let line = line.trim();
                    let (variant, code) = line.strip_prefix("Self::")?.split_once(" => ")?;
                    let code: i32 = code.trim_end_matches(',').parse().ok()?;
                    Some((code, snake(variant)))
                })
                .collect()
        };
        assert_eq!(
            documented_in_code, arms,
            "headless.rs rustdoc table disagrees with Outcome::exit_code"
        );

        // The published pages must tell the same story.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let en = std::fs::read_to_string(root.join("site/en/agents/headless.md")).unwrap();
        assert_eq!(
            code_table(&en),
            arms,
            "en headless.md exit table drifted from the code"
        );
        let zh = std::fs::read_to_string(root.join("site/zh/agents/headless.md")).unwrap();
        for (code, name) in &arms {
            assert!(
                zh.contains(&code.to_string()) && zh.contains(&format!("`{name}`")),
                "zh headless.md lost exit {code} `{name}`"
            );
        }
    }
}
