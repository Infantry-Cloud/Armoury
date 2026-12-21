//! The CVE List v5 (Story 4.4): the release URLs, the catch-up rule, and each record of a baseline or
//! delta zip validated and projected to its CNA data; one refused record refuses the document.

mod run;

pub(crate) use run::{read_baseline, read_delta, stream};

use std::{
    collections::HashSet,
    io::{Read, Seek},
    path::{Path, PathBuf},
};

use jiff::{
    Timestamp,
    civil::{Date, DateTime, Time},
    tz::Offset,
};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Error, from_json, is_cve_id, quoted, zip_members};

/// The baseline release asset is about 700 MB.
pub const BASELINE_LIMIT: u64 = 4 << 30;
/// Its one member `cves.zip` is about 770 MB.
pub const INNER_LIMIT: u64 = 8 << 30;
/// A daily delta is about 5 MB.
pub const DELTA_LIMIT: u64 = 256 << 20;
/// The largest records are about 2 MB.
pub const RECORD_LIMIT: u64 = 16 << 20;
/// A baseline holds about 445,000 records; far fewer means a broken release.
pub const BASELINE_MINIMUM: usize = 100_000;
/// A version older than this takes a new baseline instead of a month of deltas.
const MAX_AGE_DAYS: i64 = 30;
const INNER: &str = "cves.zip";

/// One CVE record as stored: its state and its CNA container's data.
#[derive(Debug, PartialEq, Serialize)]
pub struct Record {
    pub cve_id: String,
    pub state: String,
    pub assigner: Option<String>,
    pub date_updated: Option<Timestamp>,
    /// The CNA's first English description.
    pub description: Option<String>,
    pub cvss: Vec<Cvss>,
    /// The CNA `affected` array as given.
    pub affected: Option<Value>,
}

/// One CNA `cvssV*` metric.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Cvss {
    pub version: String,
    pub vector: String,
    pub base_score: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    data_type: String,
    cve_metadata: RawMetadata,
    #[serde(default)]
    containers: Option<RawContainers>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMetadata {
    cve_id: String,
    state: String,
    assigner_short_name: Option<String>,
    assigner_org_id: Option<String>,
    date_updated: Option<String>,
}

#[derive(Deserialize)]
struct RawContainers {
    cna: Option<Value>,
}

/// What a check of the CVE List does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// No snapshot, or one more than 30 days old.
    Baseline,
    /// The end-of-day delta of the current version, which gives the next day.
    Delta(Date),
    /// The current version is today's.
    Current,
}

/// The step after `current` (the newest snapshot's version) on `today` (UTC).
pub fn next(current: Option<Date>, today: Date) -> Step {
    let Some(version) = current else {
        return Step::Baseline;
    };
    let age = today
        .since(version)
        .map_or(i64::MAX, |span| i64::from(span.get_days()));
    if age > MAX_AGE_DAYS {
        Step::Baseline
    } else if version < today {
        Step::Delta(version)
    } else {
        Step::Current
    }
}

/// The releases that can hold the 00:00 UTC baseline: each hourly one of today, then of yesterday.
// NOTE: a `cve_<day>_0000Z` release sometimes holds the baseline of the day before (DW-178).
pub fn baseline_candidates(base: &Url, today: Date) -> Result<Vec<(Date, Url)>, Error> {
    let yesterday = today
        .yesterday()
        .map_err(|error| Error::Invalid(error.to_string()))?;
    let mut candidates = Vec::with_capacity(48);
    for day in [today, yesterday] {
        for hour in 0..24 {
            let path = format!("cve_{day}_{hour:02}00Z/{day}_all_CVEs_at_midnight.zip.zip");
            candidates.push((day, join(base, &path)?));
        }
    }
    Ok(candidates)
}

/// The end-of-day delta of `day`: the changes that give the state at 00:00 UTC the next day.
pub fn delta_url(base: &Url, day: Date) -> Result<Url, Error> {
    join(
        base,
        &format!("cve_{day}_at_end_of_day/{day}_delta_CVEs_at_end_of_day.zip"),
    )
}

fn join(base: &Url, path: &str) -> Result<Url, Error> {
    base.join(path)
        .map_err(|error| Error::Download(format!("the CVE List URL: {error}")))
}

/// 00:00 UTC on `day`, which a version names.
pub fn midnight(day: Date) -> Result<Timestamp, Error> {
    Offset::UTC
        .to_timestamp(day.to_datetime(Time::midnight()))
        .map_err(|error| Error::Invalid(format!("the version {day}: {error}")))
}

/// The record of member `name` when it is a CVE record of the ID its file name gives, `PUBLISHED`
/// with a CNA container or `REJECTED`.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Record, Error> {
    let refuse = |reason: String| Error::Invalid(format!("{name}: {reason}"));
    let raw: Raw = from_json(bytes).map_err(|error| {
        refuse(format!(
            "it is not a CVE record: {}",
            super::cut(&error.to_string())
        ))
    })?;
    if raw.data_type != "CVE_RECORD" {
        return Err(refuse(format!(
            "its dataType {} is not CVE_RECORD",
            quoted(&raw.data_type)
        )));
    }
    let metadata = raw.cve_metadata;
    if !is_cve_id(&metadata.cve_id) {
        return Err(refuse(format!(
            "{} is not a CVE ID",
            quoted(&metadata.cve_id)
        )));
    }
    let file = name.rsplit('/').next().unwrap_or(name);
    if file.strip_suffix(".json") != Some(metadata.cve_id.as_str()) {
        return Err(refuse(format!("it holds {}", metadata.cve_id)));
    }
    let cna = raw.containers.and_then(|containers| containers.cna);
    let cna = match (metadata.state.as_str(), cna) {
        ("PUBLISHED", Some(cna @ Value::Object(_))) => Some(cna),
        ("PUBLISHED", _) => {
            return Err(refuse("it is PUBLISHED without a CNA container".to_owned()));
        }
        ("REJECTED", cna) => cna,
        (state, _) => {
            return Err(refuse(format!(
                "its state {} is not PUBLISHED or REJECTED",
                quoted(state)
            )));
        }
    };
    let cna = cna.unwrap_or(Value::Null);
    Ok(Record {
        cve_id: metadata.cve_id,
        state: metadata.state,
        assigner: metadata.assigner_short_name.or(metadata.assigner_org_id),
        date_updated: metadata.date_updated.as_deref().and_then(time),
        description: description(&cna),
        cvss: cvss(&cna),
        affected: cna
            .get("affected")
            .filter(|affected| affected.is_array())
            .cloned(),
    })
}

/// A record time; the CVE schema allows one without an offset, which is UTC.
fn time(text: &str) -> Option<Timestamp> {
    text.parse::<Timestamp>().ok().or_else(|| {
        let local: DateTime = text.parse().ok()?;
        Offset::UTC.to_timestamp(local).ok()
    })
}

/// The first `descriptions[]` value in English (`en`, `en-US`, `en_US`).
fn description(cna: &Value) -> Option<String> {
    cna.get("descriptions")?
        .as_array()?
        .iter()
        .filter(|entry| {
            entry["lang"].as_str().is_some_and(|lang| {
                let lang = lang.to_ascii_lowercase();
                lang == "en" || lang.starts_with("en-") || lang.starts_with("en_")
            })
        })
        .find_map(|entry| {
            entry["value"]
                .as_str()
                .filter(|text| !text.trim().is_empty())
        })
        .map(str::to_owned)
}

/// Each well-typed `metrics[].cvssV*` entry in the CNA's `metrics[]` order; an ill-typed one is not a score.
fn cvss(cna: &Value) -> Vec<Cvss> {
    let Some(metrics) = cna.get("metrics").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut scores = Vec::new();
    for metric in metrics {
        for key in ["cvssV4_0", "cvssV3_1", "cvssV3_0", "cvssV2_0"] {
            let entry = &metric[key];
            let (Some(version), Some(vector), Some(base_score)) = (
                entry["version"].as_str(),
                entry["vectorString"].as_str(),
                entry["baseScore"].as_f64(),
            ) else {
                continue;
            };
            scores.push(Cvss {
                version: version.to_owned(),
                vector: vector.to_owned(),
                base_score,
            });
        }
    }
    scores
}

/// The baseline's `cves.zip`, unpacked from the release asset into `folder` (at most `INNER_LIMIT`).
pub fn unpack_baseline(asset: &Path, folder: &Path) -> Result<PathBuf, Error> {
    let unreadable = |error: &dyn std::fmt::Display| {
        Error::Invalid(format!("the baseline is not readable: {error}"))
    };
    let file = std::fs::File::open(asset).map_err(|error| unreadable(&error))?;
    let mut outer = zip::ZipArchive::new(file).map_err(|error| unreadable(&error))?;
    let mut member = outer.by_name(INNER).map_err(|error| unreadable(&error))?;
    let inner = folder.join(INNER);
    let mut out = std::fs::File::create(&inner).map_err(|error| unreadable(&error))?;
    let copied = std::io::copy(&mut member.by_ref().take(INNER_LIMIT + 1), &mut out)
        .map_err(|error| unreadable(&error))?;
    if copied > INNER_LIMIT {
        return Err(Error::Invalid(format!(
            "its {INNER} is larger than {INNER_LIMIT} bytes"
        )));
    }
    Ok(inner)
}

/// Each `CVE-*.json` record of `zip` (a baseline's `cves.zip` or a delta), validated, in archive
/// order; a CVE ID listed twice refuses it. Gives the number of records.
pub fn records<R: Read + Seek>(
    zip: R,
    mut visit: impl FnMut(Record) -> Result<(), Error>,
) -> Result<usize, Error> {
    let mut zip = zip::ZipArchive::new(zip)
        .map_err(|error| Error::Invalid(format!("the archive is not readable: {error}")))?;
    let mut seen = HashSet::new();
    let wanted = |file: &str| file.starts_with("CVE-") && file.ends_with(".json");
    zip_members(&mut zip, RECORD_LIMIT, wanted, |name, bytes| {
        let record = parse(name, bytes)?;
        if !seen.insert(record.cve_id.clone()) {
            return Err(Error::Invalid(format!("{} is listed twice", record.cve_id)));
        }
        visit(record)
    })?;
    Ok(seen.len())
}

#[cfg(test)]
mod tests;
