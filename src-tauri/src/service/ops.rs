//! Idempotent writes. A mutation may carry an `op_id`; the session records
//! the request and its result, so a client that lost the response can send
//! the same request again and get the recorded result instead of a second
//! execution, which matters for relative edits such as moves and rotations.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Operations kept per session; the oldest finished record is dropped first.
pub(super) const OP_LIMIT: usize = 64;
pub(super) const OP_ID_MAX: usize = 128;

pub(super) type Shared = Arc<Mutex<OpLog>>;

enum Outcome {
    /// Executing now; a concurrent retry is refused rather than run twice.
    Running,
    Done(Value),
}

struct Record {
    id: String,
    request: [u8; 32],
    outcome: Outcome,
}

#[derive(Default)]
pub(super) struct OpLog {
    records: VecDeque<Record>,
}

#[derive(Debug)]
pub(super) enum Begin {
    Run,
    Replay(Value),
}

/// Digest of the tool name and its arguments without `op_id`, independent of
/// object key order.
pub(super) fn request(tool: &str, args: &Value) -> [u8; 32] {
    fn feed(hash: &mut Sha256, value: &Value) {
        match value {
            Value::Object(map) => {
                let mut keys: Vec<_> = map.keys().collect();
                keys.sort();
                hash.update(b"{");
                for (i, key) in keys.into_iter().enumerate() {
                    if i > 0 {
                        hash.update(b",");
                    }
                    feed(hash, &Value::String(key.clone()));
                    hash.update(b":");
                    feed(hash, &map[key]);
                }
                hash.update(b"}");
            }
            Value::Array(items) => {
                hash.update(b"[");
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        hash.update(b",");
                    }
                    feed(hash, item);
                }
                hash.update(b"]");
            }
            leaf => hash.update(leaf.to_string().as_bytes()),
        }
    }
    let mut hash = Sha256::new();
    hash.update(tool.as_bytes());
    hash.update([0]);
    feed(&mut hash, args);
    hash.finalize().into()
}

/// Removes `op_id` from the arguments and returns it.
pub(super) fn take(args: &mut Value) -> Result<Option<String>, Box<super::schema::ArgError>> {
    let Some(id) = args.as_object_mut().and_then(|a| a.remove("op_id")) else {
        return Ok(None);
    };
    match id.as_str() {
        Some(id)
            if (1..=OP_ID_MAX).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b)) =>
        {
            Ok(Some(id.to_owned()))
        }
        _ => Err(Box::new(super::schema::ArgError::invalid_format(
            "arguments.op_id",
            id,
            &super::schema::op_id_schema(),
        ))),
    }
}

impl OpLog {
    /// Registers `id` for `request`, or returns the recorded result of the
    /// same request. Reusing an id for another request is refused.
    pub(super) fn begin(&mut self, id: &str, request: [u8; 32]) -> Result<Begin, String> {
        if let Some(record) = self.records.iter().find(|r| r.id == id) {
            if record.request != request {
                return Err(format!(
                    "op_id {id:?} was already used for a different request in this session; use a new op_id for a new operation"
                ));
            }
            return match &record.outcome {
                Outcome::Done(result) => Ok(Begin::Replay(result.clone())),
                Outcome::Running => Err(format!(
                    "Operation {id:?} is still running; retry once it returns"
                )),
            };
        }
        while self.records.len() >= OP_LIMIT {
            let Some(oldest) = self
                .records
                .iter()
                .position(|r| matches!(r.outcome, Outcome::Done(_)))
            else {
                return Err("Too many operations are running".into());
            };
            self.records.remove(oldest);
        }
        self.records.push_back(Record {
            id: id.to_owned(),
            request,
            outcome: Outcome::Running,
        });
        Ok(Begin::Run)
    }

    /// Records the result. A failed operation changed nothing, so its id is
    /// released and a retry runs it again.
    pub(super) fn finish(&mut self, id: &str, result: Option<&Value>) {
        let Some(at) = self.records.iter().position(|r| r.id == id) else {
            return;
        };
        match result {
            Some(value) => self.records[at].outcome = Outcome::Done(value.clone()),
            None => {
                self.records.remove(at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_request_digest_ignores_key_order_but_not_values() {
        let a = request("bench_set", &json!({"a": 1, "b": {"x": [1, 2], "y": "z"}}));
        let b = request("bench_set", &json!({"b": {"y": "z", "x": [1, 2]}, "a": 1}));
        assert_eq!(a, b);
        assert_ne!(
            a,
            request("bench_set", &json!({"a": 2, "b": {"x": [1, 2], "y": "z"}}))
        );
        assert_ne!(
            a,
            request("system_set", &json!({"a": 1, "b": {"x": [1, 2], "y": "z"}}))
        );
        // The digest is of the canonical compact JSON with sorted keys.
        let mut bytes = b"bench_set".to_vec();
        bytes.push(0);
        bytes.extend_from_slice(br#"{"a":1,"b":{"x":[1,2],"y":"z"}}"#);
        assert_eq!(<[u8; 32]>::from(Sha256::digest(&bytes)), a);
        // "1" and 1 differ.
        assert_ne!(
            request("t", &json!({"a": 1})),
            request("t", &json!({"a": "1"}))
        );
    }

    #[test]
    fn the_log_replays_refuses_and_releases() {
        let mut log = OpLog::default();
        let r = request("t", &json!({"x": 1}));
        assert!(matches!(log.begin("a", r).unwrap(), Begin::Run));
        // A retry while running is refused, not run again.
        assert!(log.begin("a", r).unwrap_err().contains("still running"));
        log.finish("a", Some(&json!({"revision": 7})));
        match log.begin("a", r).unwrap() {
            Begin::Replay(v) => assert_eq!(v, json!({"revision": 7})),
            Begin::Run => panic!("replayed operation ran again"),
        }
        assert!(
            log.begin("a", request("t", &json!({"x": 2})))
                .unwrap_err()
                .contains("different request")
        );
        // A failure releases the id.
        assert!(matches!(log.begin("b", r).unwrap(), Begin::Run));
        log.finish("b", None);
        assert!(matches!(log.begin("b", r).unwrap(), Begin::Run));
        log.finish("b", Some(&json!(null)));
        // Old finished records are evicted first, oldest first.
        for i in 0..OP_LIMIT {
            let id = format!("n{i}");
            assert!(matches!(log.begin(&id, r).unwrap(), Begin::Run));
            log.finish(&id, Some(&json!(i)));
        }
        assert_eq!(log.records.len(), OP_LIMIT);
        assert!(matches!(log.begin("a", r).unwrap(), Begin::Run));
    }
}
