//! OSV (Story 4.4): each record validated and projected to its keys, severity and affected packages;
//! the fleet's purls as OSV queries; the query answers; the members of the full mirror's zip.

pub(crate) mod ecosystem;
mod exclude;
pub(crate) mod fleet;
mod order;
pub(crate) mod ranges;
mod run;

pub(crate) use run::{Snapshot, Zip, activate, read_zip, stream};

pub use exclude::Exclusion;

use std::io::{Read, Seek};

use jiff::{Timestamp, Unit};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Error, cut, from_json, quoted, zip_members};

/// `all.zip` is about 3.3 GB.
pub const ALL_LIMIT: u64 = 8 << 30;
/// The largest records list thousands of versions; they are a few MB.
pub const RECORD_LIMIT: u64 = 32 << 20;
/// One querybatch answer lists IDs and times only.
pub const ANSWER_LIMIT: u64 = 64 << 20;
/// The `type` of the stored severity entry that holds the word of `database_specific.severity`.
pub const DATABASE_SPECIFIC: &str = "database_specific";
/// One OSV record as stored.
#[derive(Debug, PartialEq, Serialize)]
pub struct Record {
    pub id: String,
    /// The ID, its `aliases` and its `upstream` IDs, sorted and unique.
    pub keys: Vec<String>,
    /// `modified`, to the microsecond the column keeps.
    pub modified: Timestamp,
    /// When OSV withdrew the record: it then joins no issue.
    pub withdrawn: Option<Timestamp>,
    pub summary: Option<String>,
    pub details: Option<String>,
    pub severity: Vec<Severity>,
    pub affected: Vec<Affected>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Severity {
    #[serde(rename = "type")]
    pub kind: String,
    pub score: String,
}

/// An `affected[]` entry without its `versions` list.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Affected {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<Package>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranges: Option<Value>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub ecosystem: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purl: Option<String>,
}

#[derive(Deserialize)]
struct Raw {
    id: String,
    modified: String,
    withdrawn: Option<String>,
    aliases: Option<Vec<String>>,
    upstream: Option<Vec<String>>,
    summary: Option<String>,
    details: Option<String>,
    severity: Option<Vec<RawSeverity>>,
    affected: Option<Vec<Affected>>,
    /// Free by the schema, so no shape of it refuses the record.
    database_specific: Option<Value>,
}

/// NOTE: the schema requires `type`, but `all.zip` has entries without it (UBUNTU-CVE-2010-10005,
/// 2026-12-12); an untyped score has no label, so it is dropped rather than refusing the record.
#[derive(Deserialize)]
struct RawSeverity {
    #[serde(rename = "type")]
    kind: Option<String>,
    score: String,
}

/// The record when its `id` is not empty, `modified` and any `withdrawn` are RFC 3339 times and
/// `aliases`, `upstream`, `severity[].score` and `affected[].package {ecosystem, name}` are well typed.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Record, Error> {
    let refuse = |reason: String| Error::Invalid(format!("{name}: {reason}"));
    let raw: Raw = from_json(bytes).map_err(|error| {
        refuse(format!(
            "it is not an OSV record: {}",
            cut(&error.to_string())
        ))
    })?;
    if raw.id.trim().is_empty() {
        return Err(refuse("its id is empty".to_owned()));
    }
    let modified = time(&raw.modified).ok_or_else(|| {
        refuse(format!(
            "its modified {} is not a time",
            quoted(&raw.modified)
        ))
    })?;
    let withdrawn = raw
        .withdrawn
        .map(|text| {
            time(&text)
                .ok_or_else(|| refuse(format!("its withdrawn {} is not a time", quoted(&text))))
        })
        .transpose()?;
    let mut keys: Vec<String> = std::iter::once(raw.id.clone())
        .chain(raw.aliases.into_iter().flatten())
        .chain(raw.upstream.into_iter().flatten())
        .filter(|key| !key.is_empty())
        .collect();
    keys.sort();
    keys.dedup();
    let word = raw
        .database_specific
        .as_ref()
        .and_then(|specific| specific["severity"].as_str())
        .filter(|word| !word.trim().is_empty())
        .map(|word| Severity {
            kind: DATABASE_SPECIFIC.to_owned(),
            score: word.to_owned(),
        });
    Ok(Record {
        id: raw.id,
        keys,
        modified,
        withdrawn,
        summary: raw.summary.filter(|text| !text.trim().is_empty()),
        details: raw.details.filter(|text| !text.trim().is_empty()),
        severity: raw
            .severity
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                Some(Severity {
                    kind: entry.kind?,
                    score: entry.score,
                })
            })
            .chain(word)
            .collect(),
        affected: raw.affected.unwrap_or_default(),
    })
}

/// An RFC 3339 time, rounded to the microsecond that Postgres keeps.
pub fn time(text: &str) -> Option<Timestamp> {
    let at: Timestamp = text.parse().ok()?;
    Some(at.round(Unit::Microsecond).unwrap_or(at))
}

/// What one querybatch query asks OSV.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Query {
    /// A purl with its version, without qualifiers or subpath.
    Purl(String),
    /// An ecosystem package, where OSV has no purl mapping (Alpine by release).
    Package {
        ecosystem: String,
        name: String,
        version: String,
    },
}

impl Query {
    /// The query's JSON, with the page token of an earlier answer.
    pub fn json(&self, page_token: Option<&str>) -> Value {
        let mut query = match self {
            Self::Purl(purl) => json!({ "package": { "purl": purl } }),
            Self::Package {
                ecosystem,
                name,
                version,
            } => json!({ "package": { "name": name, "ecosystem": ecosystem }, "version": version }),
        };
        if let Some(token) = page_token {
            query["page_token"] = json!(token);
        }
        query
    }
}

/// The query for a stored purl; None for a purl without a version or one that fails to parse.
/// NOTE: OSV answers `{}` for a purl type it cannot map, but a malformed purl fails the whole batch (400).
pub fn query(purl: &str) -> Option<Query> {
    let without_subpath = purl.split_once('#').map_or(purl, |(path, _)| path);
    let (path, qualifiers) = without_subpath
        .split_once('?')
        .map_or((without_subpath, None), |(path, qualifiers)| {
            (path, Some(qualifiers))
        });
    let rest = path.strip_prefix("pkg:")?;
    let (kind, rest) = rest.split_once('/')?;
    let (coordinates, version) = rest.rsplit_once('@')?;
    let name = coordinates.rsplit('/').next().unwrap_or(coordinates);
    let well_formed = !kind.is_empty()
        && kind
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".+-".contains(character))
        && !name.is_empty()
        && !version.is_empty()
        && escaped(coordinates)
        && escaped(version);
    if !well_formed {
        return None;
    }
    if kind.eq_ignore_ascii_case("apk")
        && let Some(alpine) = alpine(coordinates, version, qualifiers)
    {
        return Some(alpine);
    }
    Some(Query::Purl(path.to_owned()))
}

/// True when each `%` starts a two-digit hex escape and the decoded text is UTF-8.
fn escaped(text: &str) -> bool {
    let bytes = text.as_bytes();
    let hex = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
    bytes
        .iter()
        .enumerate()
        .all(|(at, byte)| *byte != b'%' || (hex(at + 1) && hex(at + 2)))
        && percent_decode_str(text).decode_utf8().is_ok()
}

/// An Alpine package with its `distro=alpine-X.Y.Z` qualifier, asked by release (OSV has no purl for it).
fn alpine(coordinates: &str, version: &str, qualifiers: Option<&str>) -> Option<Query> {
    let decode = |text: &str| {
        percent_decode_str(text)
            .decode_utf8()
            .ok()
            .map(|text| text.into_owned())
    };
    let name = coordinates.strip_prefix("alpine/")?;
    let distro = qualifiers?
        .split('&')
        .find_map(|pair| pair.strip_prefix("distro="))
        .and_then(decode)?;
    let release = distro.strip_prefix("alpine-")?;
    let mut parts = release.split('.');
    let (major, minor) = (parts.next()?, parts.next()?);
    Some(Query::Package {
        ecosystem: format!("Alpine:v{major}.{minor}"),
        name: decode(name)?,
        version: decode(version)?,
    })
}

/// One vulnerability a query answer lists.
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub modified: Timestamp,
}

#[derive(Deserialize)]
struct RawAnswer {
    #[serde(default)]
    results: Vec<RawResult>,
}

#[derive(Deserialize)]
struct RawResult {
    #[serde(default)]
    vulns: Vec<RawListed>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct RawListed {
    id: String,
    modified: String,
}

/// One query's result: the vulnerabilities it lists and the token of its next page.
pub type Page = (Vec<Listed>, Option<String>);

/// A querybatch answer: one result per query, in order.
pub fn answer(bytes: &[u8], queries: usize) -> Result<Vec<Page>, Error> {
    let refuse = |reason: String| Error::Invalid(format!("the OSV query answer: {reason}"));
    let raw: RawAnswer =
        serde_json::from_slice(bytes).map_err(|error| refuse(cut(&error.to_string())))?;
    if raw.results.len() != queries {
        return Err(refuse(format!(
            "{} results for {queries} queries",
            raw.results.len()
        )));
    }
    raw.results
        .into_iter()
        .map(|result| {
            let listed = result
                .vulns
                .into_iter()
                .map(|vuln| {
                    let modified = time(&vuln.modified).ok_or_else(|| {
                        refuse(format!(
                            "the modified {} of {} is not a time",
                            quoted(&vuln.modified),
                            quoted(&vuln.id)
                        ))
                    })?;
                    if vuln.id.trim().is_empty() {
                        return Err(refuse("an id is empty".to_owned()));
                    }
                    Ok(Listed {
                        id: vuln.id,
                        modified,
                    })
                })
                .collect::<Result<_, _>>()?;
            Ok((
                listed,
                result.next_page_token.filter(|token| !token.is_empty()),
            ))
        })
        .collect()
}

/// Each `*.json` record of the full mirror's zip, validated, in archive order.
pub fn records<R: Read + Seek>(
    zip: R,
    mut visit: impl FnMut(Record) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(zip)
        .map_err(|error| Error::Invalid(format!("the archive is not readable: {error}")))?;
    zip_members(
        &mut zip,
        RECORD_LIMIT,
        |file| file.ends_with(".json"),
        |name, bytes| visit(parse(name, bytes)?),
    )
}

#[cfg(test)]
mod tests;
