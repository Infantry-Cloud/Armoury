//! The list cursor: its sort key as base64url JSON, opaque to clients and checked when read back.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Serialize, de::DeserializeOwned};

pub fn encode<T: Serialize>(after: &T) -> Option<String> {
    serde_json::to_vec(after)
        .ok()
        .map(|json| URL_SAFE_NO_PAD.encode(json))
}

/// None for text that no list gave; the caller still checks the range of what it holds.
pub fn decode<T: DeserializeOwned>(cursor: &str) -> Option<T> {
    let json = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    serde_json::from_slice(&json).ok()
}
