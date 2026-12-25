//! What a vendor's document says and what it matches, without a database: the readers of both formats,
//! the refusals, purls and the rules. An accepted document is also valid by its published schema.

mod cyclonedx;
mod matching;
mod openvex;
mod purl;

use serde_json::Value;

use super::{Document, Invalid, parse};

/// The reason why `document` is refused.
fn refused(document: &Value) -> String {
    reason(document.to_string().as_bytes())
}

fn reason(bytes: &[u8]) -> String {
    match parse(bytes) {
        Err(Invalid(reason)) => reason,
        Ok(document) => panic!("it is accepted: {document:?}"),
    }
}

/// `document` as read.
fn read(document: &Value) -> Document {
    parse(document.to_string().as_bytes()).unwrap()
}

/// `document` with the value at `pointer` changed, or removed when `to` is None.
fn with(document: &Value, pointer: &str, to: Option<Value>) -> Value {
    let mut changed = document.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = changed.pointer_mut(parent).unwrap();
    match (parent, to) {
        (Value::Object(fields), Some(value)) => {
            fields.insert(key.to_owned(), value);
        }
        (Value::Object(fields), None) => {
            fields.remove(key).unwrap();
        }
        (Value::Array(items), Some(value)) => items[key.parse::<usize>().unwrap()] = value,
        (Value::Array(items), None) => {
            items.remove(key.parse().unwrap());
        }
        (other, _) => panic!("{pointer}: {other}"),
    }
    changed
}

#[test]
fn only_json_of_a_known_format_and_version_is_read() {
    for bytes in [&b""[..], b"{", b"<bom/>", b"{} {}", b"\xff"] {
        let reason = reason(bytes);
        assert!(reason.starts_with("The document is not JSON"), "{reason}");
    }
    let unknown = "The document is neither OpenVEX 0.2.0 nor CycloneDX 1.4 to 1.6.";
    for text in [
        "[]",
        "null",
        "\"a\"",
        "{}",
        r#"{"@context": "https://openvex.dev/ns"}"#,
        r#"{"@context": "https://openvex.dev/ns/v0.0.1"}"#,
        r#"{"@context": ["https://openvex.dev/ns/v0.2.0"]}"#,
        r#"{"bomFormat": "CycloneDX"}"#,
        r#"{"bomFormat": "CycloneDX", "specVersion": "1.3"}"#,
        r#"{"bomFormat": "CycloneDX", "specVersion": 1.6}"#,
        r#"{"bomFormat": "cyclonedx", "specVersion": "1.6"}"#,
        r#"{"specVersion": "1.6"}"#,
        r#"{"document": {"category": "csaf_vex", "csaf_version": "2.0"}}"#,
    ] {
        assert_eq!(reason(text.as_bytes()), unknown, "{text}");
    }
}
