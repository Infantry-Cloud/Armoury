//! The published-package rule: the package a feed version publishes is in its SBOM exactly once,
//! with its purl; Armoury completes or adds the entry that Syft's reading of the archive lacks.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::inventory::{Error, packages::Published};

/// `foundBy` of the entry Armoury completed or added (Syft names its cataloger there).
pub const FOUND_BY: &str = "armoury-published-package";
/// Syft's version of a package whose version it could not read.
const NO_VERSION: &str = "UNKNOWN";

/// What Armoury did to the SBOM for the published package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supplied {
    /// Nothing is published apart from what Syft lists, or Syft lists it with its purl.
    None,
    /// Syft's entry of the package lacked its purl or version.
    Completed,
    /// Syft listed no entry of the package.
    Added,
}

impl Supplied {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Completed => "completed",
            Self::Added => "added",
        }
    }
}

/// The `syft-json` bytes with `published` in `artifacts`: Syft's own bytes when nothing changes,
/// else the document written again (the same input gives the same bytes).
pub fn supply(bytes: Vec<u8>, published: Option<&Published>) -> Result<(Vec<u8>, Supplied), Error> {
    let Some(published) = published else {
        return Ok((bytes, Supplied::None));
    };
    let mut document: Map<String, Value> = serde_json::from_slice(&bytes).map_err(Error::Json)?;
    let artifacts = document
        .entry("artifacts")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| Error::Json(serde::de::Error::custom("artifacts is not a list")))?;
    if artifacts
        .iter()
        .any(|entry| text(entry, "purl") == published.purl)
    {
        return Ok((bytes, Supplied::None));
    }
    let incomplete = artifacts
        .iter_mut()
        .filter(|entry| unfinished(entry, published))
        .find_map(Value::as_object_mut);
    let supplied = match incomplete {
        // The entry keeps its ID, so the relationships that name it still hold.
        Some(entry) => {
            entry.insert("version".to_owned(), json!(published.version));
            entry.insert("purl".to_owned(), json!(published.purl));
            entry.insert("foundBy".to_owned(), json!(FOUND_BY));
            Supplied::Completed
        }
        None => {
            artifacts.push(entry(published));
            Supplied::Added
        }
    };
    let written = serde_json::to_vec(&document).map_err(Error::Json)?;
    Ok((written, supplied))
}

fn text<'a>(entry: &'a Value, field: &str) -> &'a str {
    entry.get(field).and_then(Value::as_str).unwrap_or_default()
}

/// Syft's entry of the published package itself: its name and type, and its version or none.
fn unfinished(entry: &Value, published: &Published) -> bool {
    let version = text(entry, "version");
    text(entry, "name") == published.name
        && text(entry, "type") == published.package_type
        && (version == published.version || version.is_empty() || version == NO_VERSION)
}

/// A whole `syft-json` package entry; Grype takes the language from the purl. Its ID is Syft's
/// form (16 hex digits) from the purl, so it is the same on every run.
fn entry(published: &Published) -> Value {
    let hash = Sha256::digest(format!("{FOUND_BY}:{}", published.purl));
    json!({
        "id": hex::encode(&hash[..8]),
        "name": published.name,
        "version": published.version,
        "type": published.package_type,
        "foundBy": FOUND_BY,
        "locations": [],
        "licenses": [],
        "language": "",
        "cpes": [],
        "purl": published.purl,
    })
}

#[cfg(test)]
mod tests;
