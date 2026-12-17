//! Enrichment capability (Stories 4.3, 4.4): the CISA KEV catalogue, the EPSS scores, the CVE List v5
//! and OSV, fetched on a schedule in connected mode, validated whole and activated as snapshots (KEV,
//! EPSS) or versioned records (CVE List, OSV) that issues join on any alias.

pub(crate) mod cve;
pub(crate) mod epss;
pub(crate) mod kev;
pub(crate) mod osv;
pub(crate) mod records;
mod schedule;
pub(crate) mod store;
pub(crate) mod update;

pub use schedule::{interval_from_env, osv_settings_from_env};

use std::{
    collections::HashMap,
    io::{Read, Seek},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use jiff::Timestamp;
use reqwest::Url;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::PgPool;

use crate::feeds::UpdateFailure;

pub const KEV_URL: &str =
    "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";
/// It redirects to the dated file of the day.
pub const EPSS_URL: &str = "https://epss.empiricalsecurity.com/epss_scores-current.csv.gz";
/// The CVE List v5 release assets: `<tag>/<asset>` below it.
pub const CVE_LIST_URL: &str = "https://github.com/CVEProject/cvelistV5/releases/download/";
pub const OSV_API_URL: &str = "https://api.osv.dev/";
/// Every OSV record in one zip (full mirror mode).
pub const OSV_ALL_URL: &str = "https://osv-vulnerabilities.storage.googleapis.com/all.zip";
/// The scratch folders of large downloads under the temp dir; a start removes those a killed process left.
pub const SCRATCH_PREFIX: &str = "armoury-enrichment-";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("enrichment store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the download: {0}")]
    Download(String),
    /// HTTP 404: a CVE List release that is not published yet, or an OSV ID that OSV does not know.
    #[error("the download: {0} answered HTTP 404 Not Found")]
    NotPublished(String),
    #[error("the document is not valid: {0}")]
    Invalid(String),
}

/// An enrichment source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    Kev,
    Epss,
    CveList,
    Osv,
}

impl Feed {
    /// The name in `enrichment.snapshots.source`, the API and the ledger entry type.
    pub fn name(self) -> &'static str {
        match self {
            Self::Kev => "kev",
            Self::Epss => "epss",
            Self::CveList => "cve_list",
            Self::Osv => "osv",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Kev => 0,
            Self::Epss => 1,
            Self::CveList => 2,
            Self::Osv => 3,
        }
    }
}

/// How OSV records are fetched (`ARMOURY_OSV_MODE`, chart `control-plane.enrichment.osv.mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OsvMode {
    /// The records of the fleet's finding aliases only, by ID (OSV API): no package leaves.
    #[default]
    Ids,
    /// As `Ids`, and the advisories of the packages in stored SBOMs not on the exclusion list.
    Fleet,
    /// Every OSV record (`all.zip`).
    Full,
}

impl OsvMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ids => "ids",
            Self::Fleet => "fleet",
            Self::Full => "full",
        }
    }
}

/// The OSV mode and, for `fleet`, the purl prefixes never sent (`ARMOURY_OSV_EXCLUDE`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsvSettings {
    pub mode: OsvMode,
    pub exclude: osv::Exclusion,
}

/// Where the schedule fetches each source.
#[derive(Clone, Debug)]
pub struct Source {
    pub http: reqwest::Client,
    pub kev: Url,
    pub epss: Url,
    /// The CVE List release download base, ending in `/`.
    pub cve_list: Url,
    /// The OSV API base, ending in `/`.
    pub osv_api: Url,
    pub osv_all: Url,
    pub osv: OsvSettings,
    /// Where the large downloads are written (`/tmp`, chart `scratchSizeLimit`).
    pub scratch: PathBuf,
}

/// This process's last check of one source; the first check after a start derives it again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// The last check after which the source's current document was active.
    pub succeeded_at: Option<Timestamp>,
    /// The last check failed: when and why; None after a success.
    pub failure: Option<UpdateFailure>,
}

/// What fleet-scoped OSV checks remember in this process.
/// ponytail: in memory only, so a restart asks each uncovered alias once again.
#[derive(Debug, Default)]
struct OsvMemory {
    /// IDs that OSV answered 404 for, and when; a miss expires after the re-fetch time.
    misses: HashMap<String, Timestamp>,
    /// When each ID was last asked, a miss too; a record not in it counts from its snapshot's retrieval.
    fetched: HashMap<String, Timestamp>,
}

#[derive(Clone, Debug)]
pub struct Enrichment {
    pool: PgPool,
    checks: Arc<Mutex<[Check; 4]>>,
    osv: Arc<Mutex<OsvMemory>>,
}

impl Enrichment {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            checks: Arc::default(),
            osv: Arc::default(),
        }
    }

    /// The last check of `feed` in this process.
    pub fn check(&self, feed: Feed) -> Check {
        self.checks.lock().unwrap_or_else(PoisonError::into_inner)[feed.index()].clone()
    }

    pub(crate) fn set_check(&self, feed: Feed, update: impl FnOnce(&mut Check)) {
        update(&mut self.checks.lock().unwrap_or_else(PoisonError::into_inner)[feed.index()]);
    }

    fn osv_memory<T>(&self, use_memory: impl FnOnce(&mut OsvMemory) -> T) -> T {
        use_memory(&mut self.osv.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `CVE-<year>-<4 or more digits>`, the form KEV and EPSS key their entries by.
fn is_cve_id(id: &str) -> bool {
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    id.strip_prefix("CVE-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(year, number)| {
            year.len() == 4 && digits(year) && number.len() >= 4 && digits(number)
        })
}

/// A record read without U+0000, which Postgres text and jsonb refuse; JSON can hold it only escaped.
fn from_json<T: DeserializeOwned>(bytes: &[u8]) -> serde_json::Result<T> {
    if !bytes.windows(6).any(|window| window == br"\u0000") {
        return serde_json::from_slice(bytes);
    }
    let mut value: Value = serde_json::from_slice(bytes)?;
    strip_nul(&mut value);
    serde_json::from_value(value)
}

fn strip_nul(value: &mut Value) {
    match value {
        Value::String(text) => text.retain(|character| character != '\0'),
        Value::Array(items) => items.iter_mut().for_each(strip_nul),
        Value::Object(map) => {
            *map = std::mem::take(map)
                .into_iter()
                .map(|(mut key, mut value)| {
                    key.retain(|character| character != '\0');
                    strip_nul(&mut value);
                    (key, value)
                })
                .collect();
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Reads each member of `zip` whose file name `wanted` takes, whole and at most `limit` bytes, in
/// archive order; an unreadable archive or a larger member refuses it.
fn zip_members<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    limit: u64,
    wanted: impl Fn(&str) -> bool,
    mut visit: impl FnMut(&str, &[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    let unreadable = |error: &dyn std::fmt::Display| {
        Error::Invalid(format!("the archive is not readable: {error}"))
    };
    let mut bytes = Vec::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).map_err(|error| unreadable(&error))?;
        if member.is_dir() {
            continue;
        }
        let name = member
            .name()
            .map_err(|error| unreadable(&error))?
            .into_owned();
        if !wanted(name.rsplit('/').next().unwrap_or(&name)) {
            continue;
        }
        let too_large = || Error::Invalid(format!("{name} is larger than {limit} bytes"));
        if member.size() > limit {
            return Err(too_large());
        }
        bytes.clear();
        member
            .by_ref()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| unreadable(&format!("{name}: {error}")))?;
        if bytes.len() as u64 > limit {
            return Err(too_large());
        }
        visit(&name, &bytes)?;
    }
    Ok(())
}

/// The most characters of a document's text that a failure reason quotes.
const QUOTED: usize = 120;

/// `text` quoted for a failure reason, cut to `QUOTED` characters: the reason is kept and served.
fn quoted(text: &str) -> String {
    match text.char_indices().nth(QUOTED) {
        Some((end, _)) => format!("{:?}…", &text[..end]),
        None => format!("{text:?}"),
    }
}

/// `text` cut to `QUOTED` characters, like `quoted`.
fn cut(text: &str) -> String {
    match text.char_indices().nth(QUOTED) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use super::{Error, QUOTED, cut, from_json, is_cve_id, quoted, zip_members};

    #[test]
    fn a_quoted_text_is_cut_to_120_characters() {
        assert_eq!(quoted("cve,epss"), "\"cve,epss\"");
        let long = "é".repeat(QUOTED + 1);
        assert_eq!(quoted(&long), format!("\"{}\"…", "é".repeat(QUOTED)));
        assert_eq!(
            quoted(&long[..QUOTED * 2]),
            format!("{:?}", "é".repeat(QUOTED))
        );
        assert_eq!(cut(&long), format!("{}…", "é".repeat(QUOTED)));
        assert_eq!(cut("short"), "short");
    }

    #[test]
    fn a_record_is_read_without_u0000() {
        let read: serde_json::Value =
            from_json(br#"{"a\u0000b": ["x\u0000y", 1, {"c": "\u0000"}], "d": "\\u0000"}"#)
                .unwrap();
        assert_eq!(
            read,
            serde_json::json!({ "ab": ["xy", 1, { "c": "" }], "d": "\\u0000" })
        );
    }

    #[test]
    fn a_member_larger_than_the_limit_refuses_the_archive() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("small.json", options).unwrap();
        writer.write_all(b"1234").unwrap();
        writer.start_file("large.json", options).unwrap();
        writer.write_all(b"12345").unwrap();
        let mut zip = zip::ZipArchive::new(writer.finish().unwrap()).unwrap();
        let mut seen = Vec::new();
        let refused = zip_members(
            &mut zip,
            4,
            |_| true,
            |name, _| {
                seen.push(name.to_owned());
                Ok(())
            },
        );
        assert!(
            matches!(&refused, Err(Error::Invalid(reason)) if reason == "large.json is larger than 4 bytes"),
            "{refused:?}"
        );
        assert_eq!(seen, ["small.json"]);
    }

    #[test]
    fn a_cve_id_has_a_four_digit_year_and_at_least_four_digits() {
        for valid in ["CVE-2021-44228", "CVE-1999-0001", "CVE-2026-136858"] {
            assert!(is_cve_id(valid), "{valid}");
        }
        for invalid in [
            "",
            "CVE-2021-123",
            "CVE-21-44228",
            "cve-2021-44228",
            "GHSA-hrxh-6v49-42gf",
            "CVE-2021-4422x",
            "CVE-2021-44228 ",
            "CVE-2021-44228-1",
        ] {
            assert!(!is_cve_id(invalid), "{invalid:?}");
        }
    }
}
