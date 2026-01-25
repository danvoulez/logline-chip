//! json_atomic
//!
//! Minimal, self-contained implementation of "canonical JSON" + stable content id.
//!
//! In your world this already exists on crates.io (danvoulez). This local crate is
//! here so the repo is self-contained for this deliverable.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// Canonicalize a JSON value:
/// - Objects have keys sorted lexicographically
/// - Arrays preserve order but canonicalize each element
/// - Primitives unchanged
pub fn canonize(value: &Value) -> Value {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
        Value::Array(arr) => Value::Array(arr.iter().map(canonize).collect()),
        Value::Object(obj) => {
            let mut keys: Vec<&String> = obj.keys().collect();
            keys.sort();

            let mut out = Map::new();
            for k in keys {
                if let Some(v) = obj.get(k) {
                    out.insert(k.clone(), canonize(v));
                }
            }
            Value::Object(out)
        }
    }
}

/// Canonical JSON string (no whitespace), using the canonicalized value.
pub fn canon_string(value: &Value) -> String {
    // serde_json::to_string is stable given insertion order; we already sorted keys.
    serde_json::to_string(&canonize(value)).unwrap_or_else(|_| "null".to_string())
}

/// Compute a stable content id for a JSON value.
///
/// Format: `sha256:<hex>`
pub fn cid(value: &Value) -> String {
    let s = canon_string(value);
    let mut hasher = Sha256::new();
    hasher.update(s.as_bytes());
    let digest = hasher.finalize();
    format!("sha256:{}", hex::encode(digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canon_sorts_keys() {
        let v = json!({"b": 1, "a": {"y": 2, "x": 3}});
        let s = canon_string(&v);
        assert_eq!(s, r#"{"a":{"x":3,"y":2},"b":1}"#);
    }

    #[test]
    fn cid_is_stable() {
        let v1 = serde_json::json!({"a":1,"b":2});
        let v2 = serde_json::json!({"b":2,"a":1});
        assert_eq!(cid(&v1), cid(&v2));
    }
}
