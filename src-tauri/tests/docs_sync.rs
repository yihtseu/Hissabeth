//! The published agent docs restate code: the tool catalog restates
//! `registry()`, the MCP error table restates `ErrorCode`, and the headless
//! exit-code table restates `Outcome::exit_code` and its rustdoc. These tests
//! make the code authoritative — a doc that drifts from it fails CI, so the
//! docs carry no claims the code does not back.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use hissabeth_lib::service::{self, ErrorCode};

fn read(path: &str) -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(path);
    fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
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

/// Variant names declared in `enum $name` inside a Rust source file, so a new
/// variant or outcome is covered without editing this test.
fn enum_variants(source: &str, name: &str) -> Vec<String> {
    let start = source
        .find(&format!("pub enum {name}"))
        .unwrap_or_else(|| panic!("enum {name} not found"));
    let body = &source[start..];
    let open = body.find('{').unwrap();
    let depth_body = &body[open + 1..];
    let mut depth = 1;
    let mut end = 0;
    for (i, c) in depth_body.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            _ => {}
        }
    }
    depth_body[..end]
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            // Variant declarations start with a capital letter and end with `,`.
            let name = line.strip_suffix(',')?;
            (name.chars().next()?.is_ascii_uppercase() && name.chars().all(|c| c.is_alphanumeric()))
                .then(|| name.to_string())
        })
        .collect()
}

/// Rows of a Markdown table as (`| code | `name` |`) pairs: leading integer
/// cell plus the first backticked word in the row.
fn code_table(doc: &str) -> BTreeSet<(i32, String)> {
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
fn tool_catalog_matches_registry() {
    let registered: BTreeSet<&str> =
        service::registry::registry().iter().map(|spec| spec.name).collect();

    let en = read("site/en/reference/tools.md");
    let documented: BTreeSet<String> = backticks(&en)
        .into_iter()
        .map(str::to_string)
        // Non-tool spans in this page: access labels and an argument example.
        .filter(|token| !["Read", "Write", "apply", "apply: true"].contains(&token.as_str()))
        .collect();

    let missing: Vec<_> = registered
        .iter()
        .filter(|name| !documented.contains(**name))
        .collect();
    let stale: Vec<_> = documented
        .iter()
        .filter(|token| !registered.contains(token.as_str()))
        .collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "tools.md drifted from registry(): missing {missing:?}, not tools {stale:?}"
    );

    // The zh page must name every tool; only the prose is translated.
    let zh = read("site/zh/reference/tools.md");
    for name in &registered {
        assert!(zh.contains(&format!("`{name}`")), "zh tools.md lost `{name}`");
    }
}

#[test]
fn mcp_error_table_matches_error_code_enum() {
    let source = read("src-tauri/src/service/error.rs");
    let variants: BTreeSet<String> = enum_variants(&source, "ErrorCode")
        .into_iter()
        .map(|v| snake(&v))
        .collect();
    assert!(!variants.is_empty(), "ErrorCode variants not parsed");

    // The enum's serde names are the wire codes; check both against the doc.
    let en = read("site/en/agents/mcp.md");
    let zh = read("site/zh/agents/mcp.md");
    let documented: BTreeSet<String> = en
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        // The first cell of each table row is the code; later cells may
        // backtick argument names like `require_pass` or `details.tool`.
        .filter_map(|line| {
            let first_cell = line.split('|').nth(1)?;
            backticks(first_cell).into_iter().next().map(str::to_string)
        })
        .collect();

    let missing: Vec<_> = variants.difference(&documented).collect();
    let stale: Vec<_> = documented.difference(&variants).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "mcp.md error table drifted from ErrorCode: missing {missing:?}, not codes {stale:?}"
    );
    for code in &variants {
        assert!(zh.contains(&format!("`{code}`")), "zh mcp.md lost `{code}`");
    }
}

#[test]
fn headless_exit_table_matches_outcome() {
    let source = read("src-tauri/src/service/headless.rs");

    // The rustdoc table of the module is the in-code statement of the contract.
    let rustdoc: String = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .map(|line| line.trim_start_matches("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    let documented_in_code = code_table(&rustdoc);
    assert!(!documented_in_code.is_empty(), "rustdoc exit table not parsed");

    // And it must equal the match arms of `exit_code`.
    let arms: BTreeSet<(i32, String)> = {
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
    let en = code_table(&read("site/en/agents/headless.md"));
    assert_eq!(en, arms, "en headless.md exit table drifted from the code");
    let zh = read("site/zh/agents/headless.md");
    for (code, name) in &arms {
        assert!(
            zh.contains(&code.to_string()) && zh.contains(&format!("`{name}`")),
            "zh headless.md lost exit {code} `{name}`"
        );
    }
}

/// Identifiers the embedded agent instructions use that are arguments, kinds,
/// formats or warning codes rather than tool names.
const NOT_TOOLS: [&str; 9] = [
    "op_id",
    "input_hashes",
    "pending_input",
    "lens_group",
    "hidden_line",
    "layout3d",
    "field_index",
    "element_id",
    "modal_hybrid",
];

#[test]
fn embedded_agent_instructions_name_real_tools() {
    let registered: BTreeSet<&str> =
        service::registry::registry().iter().map(|spec| spec.name).collect();

    // The instruction text shipped to the in-app assistant and every MCP
    // client must not name a tool that no longer exists.
    let bridge = read("scripts/agent-bridge.ts");
    let start = bridge.find("const instructions").expect("instructions const");
    let end = bridge[start..].find(";\n").expect("instructions terminator") + start;
    let instructions = &bridge[start..end];

    let broker = read("src-tauri/src/service/broker.rs");
    let start = broker.find("\"instructions\":\"").expect("mcp instructions") + "\"instructions\":\"".len();
    let end = start + broker[start..].find('"').expect("instructions terminator");

    for text in [instructions, &broker[start..end]] {
        for token in text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')) {
            if !token.contains('_') || token.is_empty() {
                continue;
            }
            assert!(
                registered.contains(token) || NOT_TOOLS.contains(&token),
                "agent instructions name `{token}`, which is neither a tool nor a known argument/kind"
            );
        }
    }
}

#[test]
fn error_code_serde_names_are_the_documented_wire_codes() {
    // Guard the snake_case assumption the other tests make about the wire.
    for (variant, wire) in [
        (ErrorCode::UnknownTool, "unknown_tool"),
        (ErrorCode::NotInBatch, "not_in_batch"),
        (ErrorCode::InvalidArguments, "invalid_arguments"),
        (ErrorCode::RevisionConflict, "revision_conflict"),
        (ErrorCode::FileAccessDenied, "file_access_denied"),
        (ErrorCode::LabCheckFailed, "lab_check_failed"),
        (ErrorCode::Rejected, "rejected"),
    ] {
        assert_eq!(serde_json::to_value(variant).unwrap(), wire);
    }
}
