//! endoflife.date end-of-life data (Story 4.9): the `products/full` document read and validated whole,
//! keeping the release cycles of each product under each of its covered package purls.

mod matching;
pub(crate) mod read;

pub use matching::{Cycle, Status, judge, purl_key};

use std::collections::{BTreeSet, HashSet};

use jiff::{Timestamp, civil::Date};
use serde::Deserialize;

use super::{Error, cut, quoted};

/// The document is about 3 MB; the download stops and refuses an answer once it passes this.
pub const LIMIT: u64 = 64 << 20;
/// The purl types of packages in an SBOM that the dataset names (architecture, End-of-life data).
pub const COVERED: [&str; 12] = [
    "npm", "pypi", "maven", "golang", "cargo", "nuget", "gem", "composer", "deb", "rpm", "apk",
    "generic",
];

#[derive(Deserialize)]
struct Raw {
    schema_version: String,
    generated_at: String,
    total: i64,
    result: Vec<RawProduct>,
}

#[derive(Deserialize)]
struct RawProduct {
    name: String,
    identifiers: Vec<RawIdentifier>,
    releases: Vec<RawRelease>,
}

#[derive(Deserialize)]
struct RawIdentifier {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRelease {
    name: String,
    is_eol: bool,
    eol_from: Option<String>,
}

/// A validated document: its `generated_at` and the cycles of each covered purl.
#[derive(Debug, PartialEq, Eq)]
pub struct Dataset {
    /// `generated_at`, as a UTC time.
    pub version: String,
    pub published: Timestamp,
    pub rows: Vec<Row>,
}

/// One release cycle of one product under one of its purl keys.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Row {
    pub purl: String,
    pub product: String,
    pub cycle: String,
    pub eol_from: Option<Date>,
    pub is_eol: bool,
}

/// The dataset when it is schema 1.x within `LIMIT`, `total` counts its products, names are unique, each
/// `eolFrom` is a date and some product has a covered purl; else refused whole.
pub fn parse(bytes: &[u8]) -> Result<Dataset, Error> {
    let refuse = |reason: String| Error::Invalid(reason);
    if bytes.len() as u64 > LIMIT {
        return Err(refuse(format!("it is larger than {LIMIT} bytes")));
    }
    let raw: Raw = serde_json::from_slice(bytes).map_err(|error| {
        refuse(format!(
            "it is not an endoflife.date products document: {}",
            cut(&error.to_string())
        ))
    })?;
    if !raw.schema_version.starts_with("1.") {
        return Err(refuse(format!(
            "its schema_version {} is not 1.x",
            quoted(&raw.schema_version)
        )));
    }
    let published: Timestamp = raw.generated_at.parse().map_err(|_| {
        refuse(format!(
            "its generated_at {} is not a time",
            quoted(&raw.generated_at)
        ))
    })?;
    let listed = raw.result.len();
    if raw.total <= 0 || usize::try_from(raw.total).ok() != Some(listed) {
        return Err(refuse(format!(
            "its total {} is not its {listed} products, or not above 0",
            raw.total
        )));
    }
    let mut products = HashSet::with_capacity(listed);
    let mut rows = BTreeSet::new();
    for product in raw.result {
        let name = product.name.trim();
        if name.is_empty() {
            return Err(refuse("a product has no name".to_owned()));
        }
        if !products.insert(name.to_owned()) {
            return Err(refuse(format!(
                "the product {} is listed twice",
                quoted(name)
            )));
        }
        let cycles = cycles(name, &product.releases)?;
        for purl in purls(name, &product.identifiers)? {
            for (cycle, eol_from, is_eol) in &cycles {
                rows.insert(Row {
                    purl: purl.clone(),
                    product: name.to_owned(),
                    cycle: cycle.clone(),
                    eol_from: *eol_from,
                    is_eol: *is_eol,
                });
            }
        }
    }
    if rows.is_empty() {
        return Err(refuse(
            "no product has a cycle and a package purl".to_owned(),
        ));
    }
    Ok(Dataset {
        version: published.to_string(),
        published,
        rows: rows.into_iter().collect(),
    })
}

/// The product's purl keys of a covered type; a covered purl that is not `pkg:<type>/<name>` refuses it.
fn purls(product: &str, identifiers: &[RawIdentifier]) -> Result<BTreeSet<String>, Error> {
    let mut keys = BTreeSet::new();
    for identifier in identifiers.iter().filter(|found| found.kind == "purl") {
        let kind = identifier
            .id
            .strip_prefix("pkg:")
            .and_then(|rest| rest.trim_start_matches('/').split('/').next())
            .map(str::to_ascii_lowercase);
        if !kind.is_some_and(|kind| COVERED.contains(&kind.as_str())) {
            continue;
        }
        let key = purl_key(&identifier.id).ok_or_else(|| {
            Error::Invalid(format!(
                "the purl {} of {} is not pkg:<type>/<name>",
                quoted(&identifier.id),
                quoted(product)
            ))
        })?;
        keys.insert(key);
    }
    Ok(keys)
}

/// Each release's cycle name, `eolFrom` and `isEol`.
fn cycles(
    product: &str,
    releases: &[RawRelease],
) -> Result<Vec<(String, Option<Date>, bool)>, Error> {
    let mut seen = HashSet::with_capacity(releases.len());
    let mut cycles = Vec::with_capacity(releases.len());
    for release in releases {
        let cycle = release.name.trim();
        if cycle.is_empty() {
            return Err(Error::Invalid(format!(
                "a cycle of {} has no name",
                quoted(product)
            )));
        }
        if !seen.insert(cycle) {
            return Err(Error::Invalid(format!(
                "the cycle {} of {} is listed twice",
                quoted(cycle),
                quoted(product)
            )));
        }
        let eol_from = release
            .eol_from
            .as_deref()
            .map(|text| {
                text.parse::<Date>()
                    .ok()
                    .filter(|_| text.len() == 10)
                    .ok_or_else(|| {
                        Error::Invalid(format!(
                            "the eolFrom {} of {} {} is not a date",
                            quoted(text),
                            quoted(product),
                            quoted(cycle)
                        ))
                    })
            })
            .transpose()?;
        cycles.push((cycle.to_owned(), eol_from, release.is_eol));
    }
    Ok(cycles)
}

#[cfg(test)]
mod tests;
