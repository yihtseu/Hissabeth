// SPDX-License-Identifier: GPL-3.0-or-later
// MCP tool schemas and strict JSON-schema argument validation.
use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::Value;

pub(super) fn derived<T: JsonSchema>() -> Value {
    use schemars::transform::{RecursiveTransform, Transform};
    let mut schema = schema_for::<T>(SchemaSettings::default());
    RecursiveTransform(|s: &mut schemars::Schema| {
        s.remove("default");
        s.remove("format");
        s.remove("description");
    })
    .transform(&mut schema);
    schema.to_value()
}

/// The schema of the optional `op_id` every mutation accepts.
pub(super) fn op_id_schema() -> Value {
    serde_json::json!({
        "type": "string",
        "minLength": 1,
        "maxLength": super::ops::OP_ID_MAX,
        "pattern": "^[A-Za-z0-9._:-]+$",
        "description": "Optional idempotency key. Sending the same op_id with the same request again in this session returns the recorded result without executing it; the same op_id with a different request is refused."
    })
}

/// Adds the optional `op_id` every mutation accepts.
pub(super) fn with_op_id(mut schema: Value) -> Value {
    if let Some(properties) = schema["properties"].as_object_mut() {
        properties.insert("op_id".into(), op_id_schema());
    }
    schema
}

pub(super) fn result<T: JsonSchema>() -> Value {
    schema_for::<T>(SchemaSettings::default().for_serialize()).to_value()
}

fn schema_for<T: JsonSchema>(mut settings: SchemaSettings) -> schemars::Schema {
    settings.inline_subschemas = true;
    settings.into_generator().subschema_for::<T>()
}

pub fn system_schema() -> Value {
    derived::<super::System>()
}
pub fn bench_schema() -> Value {
    derived::<super::bench::Bench>()
}

/// What is wrong with an argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// No alternative of a `oneOf`/`anyOf` accepts the value; see `alternatives`.
    InvalidDefinition,
    /// More than one `oneOf` alternative accepts the value.
    AmbiguousDefinition,
    InvalidType,
    /// Not the constant or one of the `allowed` values.
    UnknownValue,
    /// Outside `minimum`..`maximum` (or the exclusive bounds).
    OutOfRange,
    TextTooLarge,
    /// Array length outside `min_items`..`max_items`.
    InvalidLength,
    Missing,
    UnknownArgument,
    /// Valid alone, but excludes the arguments in `conflicts`.
    Conflicting,
    /// A string of the wrong length or form; see `min_length`, `max_length`
    /// and `pattern`.
    InvalidFormat,
}

/// A refused argument as named fields: the problem, the JSON path of the
/// value, and the limits it broke where the schema states them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, JsonSchema)]
pub struct ArgError {
    pub problem: Problem,
    /// Path of the value, e.g. `arguments.steps[1].args.bench`; for a missing
    /// or unknown key, the path of that key.
    pub path: String,
    /// The refused value, for range and value problems.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclusive_minimum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclusive_maximum: Option<f64>,
    /// The accepted values of an enumeration or constant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_items: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_items: Option<u64>,
    /// Why each alternative refused the value, for `invalid_definition`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<Value>")]
    pub alternatives: Vec<ArgError>,
    /// The given arguments this one excludes, for `conflicting`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    /// String length bounds, for `invalid_format`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u64>,
    /// The regular expression the string must match, for `invalid_format`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

impl ArgError {
    fn new(problem: Problem, path: impl Into<String>) -> Self {
        Self {
            problem,
            path: path.into(),
            value: None,
            minimum: None,
            maximum: None,
            exclusive_minimum: None,
            exclusive_maximum: None,
            allowed: None,
            min_items: None,
            max_items: None,
            alternatives: vec![],
            conflicts: vec![],
            min_length: None,
            max_length: None,
            pattern: None,
        }
    }

    /// A string that breaks its schema's `minLength`, `maxLength` or
    /// `pattern`, with all three as declared.
    pub(super) fn invalid_format(path: &str, value: Value, schema: &Value) -> Self {
        Self {
            value: Some(value),
            min_length: schema["minLength"].as_u64(),
            max_length: schema["maxLength"].as_u64(),
            pattern: schema["pattern"].as_str().map(str::to_owned),
            ..Self::new(Problem::InvalidFormat, path)
        }
    }

    pub(super) fn missing(path: &str) -> Self {
        Self::new(Problem::Missing, path)
    }

    pub(super) fn conflicting(path: &str, conflicts: Vec<String>) -> Self {
        Self {
            conflicts,
            ..Self::new(Problem::Conflicting, path)
        }
    }

    pub fn message(&self) -> String {
        let path = &self.path;
        match self.problem {
            Problem::InvalidDefinition => format!(
                "Invalid definition at {path}: {}",
                self.alternatives
                    .iter()
                    .map(ArgError::message)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Problem::AmbiguousDefinition => format!("Ambiguous definition at {path}"),
            Problem::InvalidType => format!("Invalid type at {path}"),
            Problem::UnknownValue => format!("Unknown value at {path}"),
            Problem::OutOfRange => format!("Value outside range at {path}"),
            Problem::TextTooLarge => format!("Text too large at {path}"),
            Problem::InvalidLength => format!("Invalid array length at {path}"),
            Problem::Missing => format!("Missing {path}"),
            Problem::UnknownArgument => format!("Unknown argument {path}"),
            Problem::Conflicting => {
                format!("{path} excludes {}", self.conflicts.join(" and "))
            }
            Problem::InvalidFormat => {
                let mut rules = vec![];
                match (self.min_length, self.max_length) {
                    (Some(a), Some(b)) if a == b => rules.push(format!("{a} characters")),
                    (Some(a), Some(b)) => rules.push(format!("{a} to {b} characters")),
                    (Some(a), None) => rules.push(format!("at least {a} characters")),
                    (None, Some(b)) => rules.push(format!("at most {b} characters")),
                    (None, None) => {}
                }
                if let Some(pattern) = &self.pattern {
                    rules.push(format!("matching {pattern}"));
                }
                format!("Invalid format at {path}: expected {}", rules.join(", "))
            }
        }
    }
}

/// A refusal, boxed: an argument error is large beside `Ok(())`.
fn fail(error: ArgError) -> Result<(), Box<ArgError>> {
    Err(Box::new(error))
}

/// Validates `value` against `schema`, returning the first refusal as fields.
pub fn check_schema(value: &Value, schema: &Value, path: &str) -> Result<(), Box<ArgError>> {
    if schema == &Value::Bool(true) {
        return Ok(());
    }
    if let Some(choices) = schema["oneOf"]
        .as_array()
        .or_else(|| schema["anyOf"].as_array())
    {
        let results: Vec<_> = choices
            .iter()
            .map(|s| check_schema(value, s, path))
            .collect();
        let matching = results.iter().filter(|r| r.is_ok()).count();
        return if matching == 1 || (schema.get("anyOf").is_some() && matching > 0) {
            Ok(())
        } else if matching == 0 {
            fail(ArgError {
                alternatives: results
                    .into_iter()
                    .filter_map(Result::err)
                    .map(|e| *e)
                    .collect(),
                ..ArgError::new(Problem::InvalidDefinition, path)
            })
        } else {
            fail(ArgError::new(Problem::AmbiguousDefinition, path))
        };
    }
    let matches = |kind: &str| match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.as_f64().is_some_and(|n| n.is_finite()),
        "integer" => value.as_u64().is_some(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => false,
    };
    let valid = if let Some(k) = schema["type"].as_str() {
        matches(k)
    } else if let Some(kinds) = schema["type"].as_array() {
        kinds.iter().any(|k| matches(k.as_str().unwrap_or("")))
    } else {
        true
    };
    if !valid {
        return fail(ArgError::new(Problem::InvalidType, path));
    }
    let unknown = |allowed: Vec<Value>| ArgError {
        value: Some(value.clone()),
        allowed: Some(allowed),
        ..ArgError::new(Problem::UnknownValue, path)
    };
    if let Some(expected) = schema.get("const")
        && value != expected
    {
        return fail(unknown(vec![expected.clone()]));
    }
    if value.is_null() {
        return Ok(());
    }
    if let Some(n) = value.as_f64() {
        let bound = |key: &str| schema[key].as_f64();
        let below =
            |b: Option<f64>, inclusive: bool| b.is_some_and(|b| n < b || (!inclusive && n == b));
        let above =
            |b: Option<f64>, inclusive: bool| b.is_some_and(|b| n > b || (!inclusive && n == b));
        if below(bound("minimum"), true)
            || above(bound("maximum"), true)
            || below(bound("exclusiveMinimum"), false)
            || above(bound("exclusiveMaximum"), false)
        {
            return fail(ArgError {
                value: Some(value.clone()),
                minimum: bound("minimum"),
                maximum: bound("maximum"),
                exclusive_minimum: bound("exclusiveMinimum"),
                exclusive_maximum: bound("exclusiveMaximum"),
                ..ArgError::new(Problem::OutOfRange, path)
            });
        }
    }
    if let Some(allowed) = schema["enum"].as_array()
        && !allowed.contains(value)
    {
        return fail(unknown(allowed.clone()));
    }
    if let Some(text) = value.as_str() {
        if text.len() > 8_000_000 {
            return fail(ArgError::new(Problem::TextTooLarge, path));
        }
        // JSON Schema counts characters (code points) and leaves `pattern`
        // unanchored, as `is_match` does. A pattern that does not compile is
        // a schema bug, caught by `every_schema_pattern_compiles`.
        let chars = text.chars().count() as u64;
        let short = schema["minLength"].as_u64().is_some_and(|n| chars < n);
        let long = schema["maxLength"].as_u64().is_some_and(|n| chars > n);
        let unmatched = schema["pattern"]
            .as_str()
            .and_then(|p| regex::Regex::new(p).ok())
            .is_some_and(|re| !re.is_match(text));
        if short || long || unmatched {
            return fail(ArgError::invalid_format(path, value.clone(), schema));
        }
    }
    if let Some(items) = value.as_array() {
        let min = schema["minItems"].as_u64().unwrap_or(0);
        let max = schema["maxItems"].as_u64().unwrap_or(100_000);
        if (items.len() as u64) < min || items.len() as u64 > max {
            return fail(ArgError {
                min_items: Some(min),
                max_items: Some(max),
                ..ArgError::new(Problem::InvalidLength, path)
            });
        }
        for (i, v) in items.iter().enumerate() {
            check_schema(v, &schema["items"], &format!("{path}[{i}]"))?;
        }
    }
    if let Some(object) = value.as_object() {
        if let Some(required) = schema["required"].as_array() {
            for key in required {
                let key = key.as_str().unwrap();
                if !object.contains_key(key) {
                    return fail(ArgError::new(Problem::Missing, format!("{path}.{key}")));
                }
            }
        }
        for (key, v) in object {
            let child = schema["properties"]
                .get(key)
                .or_else(|| {
                    schema
                        .get("additionalProperties")
                        .filter(|extra| **extra != false)
                })
                .ok_or_else(|| ArgError::new(Problem::UnknownArgument, format!("{path}.{key}")))?;
            check_schema(v, child, &format!("{path}.{key}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use serde_json::json;

    fn sort(items: &mut [Value]) {
        items.sort_by_cached_key(Value::to_string);
    }

    // Compare assertion keywords. Expand nullable types and alternatives grouped
    // by a required discriminator into the same disjoint oneOf representation.
    fn canonical(mut schema: Value) -> Value {
        let obj = schema.as_object_mut().unwrap();
        for annotation in ["title", "description", "format", "default"] {
            obj.remove(annotation);
        }
        if let Some(constant) = obj.remove("const") {
            obj.insert("enum".into(), json!([constant]));
        }
        if let Some(types) = obj.get("type").and_then(Value::as_array).cloned() {
            let allows_null = obj
                .get("enum")
                .and_then(Value::as_array)
                .is_none_or(|values| values.contains(&Value::Null));
            let branches: Vec<_> = types
                .into_iter()
                .filter(|t| t != "null" || allows_null)
                .map(|t| {
                    if t == "null" {
                        return json!({"type":"null"});
                    }
                    let mut branch = schema.clone();
                    branch["type"] = t;
                    if let Some(values) = branch.get_mut("enum").and_then(Value::as_array_mut) {
                        values.retain(|v| !v.is_null());
                    }
                    branch
                })
                .collect();
            return canonical(json!({"oneOf":branches}));
        }
        if let Some(choices) = obj.remove("anyOf") {
            // The only anyOf emitted by these types is Option<tagged enum>.
            let choices = choices.as_array().unwrap();
            assert_eq!(choices.len(), 2);
            assert_eq!(choices[1], json!({"type":"null"}));
            assert!(
                choices[0]["oneOf"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|s| s["type"] == "object")
            );
            obj.insert("oneOf".into(), Value::Array(choices.clone()));
        }
        if let Some(choices) = obj.remove("oneOf") {
            let mut branches = Vec::new();
            for branch in choices.as_array().unwrap() {
                let normalized = canonical(branch.clone());
                if let Some(nested) = normalized["oneOf"].as_array()
                    && normalized.as_object().unwrap().len() == 1
                {
                    branches.extend(nested.iter().cloned());
                } else if let Some(tags) = normalized
                    .pointer("/properties/kind/enum")
                    .and_then(Value::as_array)
                    && tags.len() > 1
                    && normalized["required"]
                        .as_array()
                        .unwrap()
                        .contains(&json!("kind"))
                {
                    for tag in tags {
                        let mut single = normalized.clone();
                        single["properties"]["kind"]["enum"] = json!([tag]);
                        branches.push(single);
                    }
                } else {
                    branches.push(normalized);
                }
            }
            sort(&mut branches);
            obj.insert("oneOf".into(), Value::Array(branches));
        }
        if let Some(properties) = obj.get_mut("properties").and_then(Value::as_object_mut) {
            for child in properties.values_mut() {
                *child = canonical(child.take());
            }
            if properties.is_empty() {
                obj.remove("properties");
            }
        }
        if let Some(items) = obj.get_mut("items") {
            *items = canonical(items.take());
        }
        if let Some(required) = obj.get_mut("required").and_then(Value::as_array_mut) {
            sort(required);
            if required.is_empty() {
                obj.remove("required");
            }
        }
        if let Some(values) = obj.get_mut("enum").and_then(Value::as_array_mut) {
            sort(values);
            if values.iter().all(|v| v.as_u64().is_some()) && obj.get("minimum") == Some(&json!(0))
            {
                obj.remove("minimum");
            }
        }
        schema
    }

    #[test]
    fn every_schema_pattern_compiles() {
        fn walk(value: &Value, found: &mut usize) {
            match value {
                Value::Object(map) => {
                    if let Some(Value::String(p)) = map.get("pattern") {
                        regex::Regex::new(p).unwrap_or_else(|e| panic!("{p}: {e}"));
                        *found += 1;
                    }
                    map.values().for_each(|v| walk(v, found));
                }
                Value::Array(items) => items.iter().for_each(|v| walk(v, found)),
                _ => {}
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = super::super::Workspace::open(dir.path().join("system.json")).unwrap();
        let response =
            super::super::rpc(json!({"id":1,"method":"tools/list"}), &mut workspace).unwrap();
        let mut found = 0;
        walk(&response["result"]["tools"], &mut found);
        assert!(found > 0);
    }

    #[test]
    fn tools_list_matches_published_contract() {
        let expected: Vec<Value> =
            serde_json::from_str(include_str!("../../tests/fixtures/tools_list_before.json"))
                .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = super::super::Workspace::open(dir.path().join("system.json")).unwrap();
        let response =
            super::super::rpc(json!({"id":1,"method":"tools/list"}), &mut workspace).unwrap();
        let listed = &response["result"]["tools"];
        let actual = listed.as_array().unwrap();
        assert_eq!(actual.len(), expected.len());
        for (tool, old) in actual.iter().zip(expected) {
            assert_eq!(tool["name"], old["name"]);
            assert_eq!(tool["description"], old["description"]);
            assert_eq!(
                canonical(tool["inputSchema"].clone()),
                canonical(old["inputSchema"].clone()),
                "{}",
                tool["name"]
            );
        }
    }
}
