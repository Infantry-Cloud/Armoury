//! Enrichment capability (Story 4.3): the CISA KEV catalogue and the EPSS scores, fetched on a
//! schedule in connected mode, validated whole and activated as snapshots that issues join on any alias.

mod epss;
mod kev;
mod schedule;
mod store;
mod update;

pub use schedule::interval_from_env;

use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use reqwest::Url;
use sqlx::PgPool;

use crate::feeds::UpdateFailure;

pub const KEV_URL: &str =
    "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";
/// It redirects to the dated file of the day.
pub const EPSS_URL: &str = "https://epss.empiricalsecurity.com/epss_scores-current.csv.gz";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("enrichment store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the download: {0}")]
    Download(String),
    #[error("the document is not valid: {0}")]
    Invalid(String),
}

/// An enrichment source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    Kev,
    Epss,
}

impl Feed {
    /// The name in `enrichment.snapshots.source`, the API and the ledger entry type.
    pub fn name(self) -> &'static str {
        match self {
            Self::Kev => "kev",
            Self::Epss => "epss",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Kev => 0,
            Self::Epss => 1,
        }
    }
}

/// Where the schedule fetches each source.
#[derive(Clone, Debug)]
pub struct Source {
    pub http: reqwest::Client,
    pub kev: Url,
    pub epss: Url,
}

/// This process's last check of one source; the first check after a start derives it again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// The last check after which the source's current document was active.
    pub succeeded_at: Option<Timestamp>,
    /// The last check failed: when and why; None after a success.
    pub failure: Option<UpdateFailure>,
}

#[derive(Clone, Debug)]
pub struct Enrichment {
    pool: PgPool,
    checks: Arc<Mutex<[Check; 2]>>,
}

impl Enrichment {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            checks: Arc::default(),
        }
    }

    /// The last check of `feed` in this process.
    pub fn check(&self, feed: Feed) -> Check {
        self.checks.lock().unwrap_or_else(PoisonError::into_inner)[feed.index()].clone()
    }

    fn set_check(&self, feed: Feed, update: impl FnOnce(&mut Check)) {
        update(&mut self.checks.lock().unwrap_or_else(PoisonError::into_inner)[feed.index()]);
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
    use super::{QUOTED, cut, is_cve_id, quoted};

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
