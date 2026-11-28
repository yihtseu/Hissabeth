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
