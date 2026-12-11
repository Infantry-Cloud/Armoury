//! The CISA KEV catalogue: its JSON read and validated whole, else refused.

use std::collections::HashSet;

use jiff::{Timestamp, civil::Date};
use serde::Deserialize;

use super::{Error, cut, is_cve_id, quoted};

/// The catalogue is about 1.8 MB; a larger answer is refused before it is read.
pub const LIMIT: u64 = 64 << 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    catalog_version: String,
    date_released: String,
    count: i64,
    vulnerabilities: Vec<RawEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEntry {
    #[serde(rename = "cveID")]
    cve_id: String,
    date_added: String,
}

/// A validated catalogue.
#[derive(Debug, PartialEq, Eq)]
pub struct Catalogue {
    /// `catalogVersion`.
    pub version: String,
    /// `dateReleased`.
    pub published: Timestamp,
    pub entries: Vec<Entry>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub cve_id: String,
    pub added: Date,
}

/// The catalogue, when `count` is the number of entries and above 0, each `cveID` is a unique CVE
/// ID, each `dateAdded` a date, `catalogVersion` not empty and `dateReleased` a time.
pub fn parse(bytes: &[u8]) -> Result<Catalogue, Error> {
    let refuse = |reason: String| Error::Invalid(reason);
    let raw: Raw = serde_json::from_slice(bytes).map_err(|error| {
        refuse(format!(
            "it is not a KEV catalogue: {}",
            cut(&error.to_string())
        ))
    })?;
    let version = raw.catalog_version.trim();
    if version.is_empty() {
        return Err(refuse("its catalogVersion is empty".to_owned()));
    }
    let published: Timestamp = raw.date_released.parse().map_err(|_| {
        refuse(format!(
            "its dateReleased {} is not a time",
            quoted(&raw.date_released)
        ))
    })?;
    let listed = raw.vulnerabilities.len();
    if raw.count <= 0 || usize::try_from(raw.count).ok() != Some(listed) {
        return Err(refuse(format!(
            "its count {} is not its {listed} entries, or not above 0",
            raw.count
        )));
    }
    let mut seen = HashSet::with_capacity(listed);
    let mut entries = Vec::with_capacity(listed);
    for raw in raw.vulnerabilities {
        if !is_cve_id(&raw.cve_id) {
            return Err(refuse(format!("{} is not a CVE ID", quoted(&raw.cve_id))));
        }
        if !seen.insert(raw.cve_id.clone()) {
            return Err(refuse(format!("{} is listed twice", raw.cve_id)));
        }
        let added = raw
            .date_added
            .parse::<Date>()
            .ok()
            .filter(|_| raw.date_added.len() == 10);
        let Some(added) = added else {
            return Err(refuse(format!(
                "the dateAdded {} of {} is not a date",
                quoted(&raw.date_added),
                raw.cve_id
            )));
        };
        entries.push(Entry {
            cve_id: raw.cve_id,
            added,
        });
    }
    Ok(Catalogue {
        version: version.to_owned(),
        published,
        entries,
    })
}

#[cfg(test)]
mod tests;
