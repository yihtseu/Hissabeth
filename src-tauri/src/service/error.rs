//! Tool errors with a stable code and named fields beside the message, so a
//! client (or the headless runner) branches on the code and reads the facts
//! from fields rather than parsing the sentence.
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

/// The kind of refusal or failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// No tool of that name; `details.tool`.
    UnknownTool,
    /// The tool may not run inside a batch; `details.tool`.
    NotInBatch,
    /// The arguments break the tool's schema; `details` is the argument error
    /// (`problem`, `path` and the limits broken).
    InvalidArguments,
    /// The workspace revision moved; `details.expected` and `details.current`.
    RevisionConflict,
    /// A path lies outside the agent file scope; `details.path` and `details.resolved`.
    FileAccessDenied,
    /// `require_pass` was set and the lab check did not pass; `details` is the
    /// whole lab check report.
    LabCheckFailed,
    /// The command refused its input or could not compute it.
    Rejected,
}

#[derive(Clone, Debug)]
pub struct ToolError {
    pub code: ErrorCode,
    pub message: String,
    /// An object of named facts, or null.
    pub details: Value,
}

impl ToolError {
    pub fn new(code: ErrorCode, message: impl Into<String>, details: Value) -> Self {
        Self {
            code,
            message: message.into(),
            details,
        }
    }
}

impl From<String> for ToolError {
    /// A refusal from a handler. The stale-revision refusal keeps its code:
    /// commands check the revision up front with both revisions as fields,
    /// and a writer that moved the revision after that check lands here.
    fn from(message: String) -> Self {
        let code = if message == super::STALE {
            ErrorCode::RevisionConflict
        } else {
            ErrorCode::Rejected
        };
        Self::new(code, message, Value::Null)
    }
}

impl From<&str> for ToolError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl From<ToolError> for String {
    fn from(error: ToolError) -> Self {
        error.message
    }
}

impl From<super::schema::ArgError> for ToolError {
    fn from(error: super::schema::ArgError) -> Self {
        let message = error.message();
        Self::new(
            ErrorCode::InvalidArguments,
            message,
            serde_json::to_value(error).unwrap_or(Value::Null),
        )
    }
}

impl From<Box<super::schema::ArgError>> for ToolError {
    fn from(error: Box<super::schema::ArgError>) -> Self {
        (*error).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const SRC: &str = include_str!("error.rs");

    /// A repository file, read from the workspace root above this crate.
    fn repo_file(path: &str) -> String {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(path);
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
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

    /// Variants declared in `enum ErrorCode`, so a new variant is covered
    /// without editing this test.
    fn enum_variants(source: &str) -> Vec<String> {
        let start = source.find("pub enum ErrorCode").expect("ErrorCode enum");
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
                let name = line.strip_suffix(',')?;
                (name.chars().next()?.is_ascii_uppercase()
                    && name.chars().all(|c| c.is_alphanumeric()))
                .then(|| name.to_string())
            })
            .collect()
    }

    #[test]
    fn mcp_error_table_matches_error_code_enum() {
        let variants: BTreeSet<String> =
            enum_variants(SRC).into_iter().map(|v| snake(&v)).collect();
        assert!(!variants.is_empty(), "ErrorCode variants not parsed");

        // The enum's serde names are the wire codes; the error table lists them.
        let en = repo_file("site/en/agents/mcp.md");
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

        let zh = repo_file("site/zh/agents/mcp.md");
        for code in &variants {
            assert!(zh.contains(&format!("`{code}`")), "zh mcp.md lost `{code}`");
        }
    }

    #[test]
    fn error_code_serde_names_are_the_documented_wire_codes() {
        // Guard the snake_case assumption the other test makes about the wire.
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
}
