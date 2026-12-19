//! The stale rule of each source: its `as_of` against the answer's server time and its threshold.

use std::time::Duration;

use armoury_httpapi::models;
use jiff::{SignedDuration, Timestamp};

use crate::{enrichment::Check, feeds::UpdateFailure, postgres::interval_setting};

/// A connected daily feed is stale after this (chart `control-plane.freshness.staleAfter.*`).
pub const DAILY_DEFAULT: Duration = Duration::from_secs(48 * 3600);
/// The air-gapped bundle, and so every feed it brings, is stale after this
/// (chart `control-plane.freshness.bundleStaleAfter`).
pub const BUNDLE_DEFAULT: Duration = Duration::from_secs(7 * 24 * 3600);
/// The package index is stale after this many missed re-enumerations.
pub const SBOM_INDEX_INTERVALS: u32 = 4;

/// The stale threshold of each feed when connected, and of the bundle when air-gapped (PROC2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub vulnerability_db: Duration,
    pub kev: Duration,
    pub epss: Duration,
    pub cve_list: Duration,
    pub osv: Duration,
    pub end_of_life: Duration,
    pub bundle: Duration,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            vulnerability_db: DAILY_DEFAULT,
            kev: DAILY_DEFAULT,
            epss: DAILY_DEFAULT,
            cve_list: DAILY_DEFAULT,
            osv: DAILY_DEFAULT,
            end_of_life: DAILY_DEFAULT,
            bundle: BUNDLE_DEFAULT,
        }
    }
}

impl Thresholds {
    /// `ARMOURY_STALE_AFTER_<FEED>` and `ARMOURY_BUNDLE_STALE_AFTER`, like `48h`; Err names a
    /// setting that is zero, has no unit or is unreadable.
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    fn read(setting: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let read = |name: &str, default| {
            interval_setting(name, setting(name).as_deref(), default, "48h or 168h")
        };
        Ok(Self {
            vulnerability_db: read("ARMOURY_STALE_AFTER_VULNERABILITY_DB", DAILY_DEFAULT)?,
            kev: read("ARMOURY_STALE_AFTER_KEV", DAILY_DEFAULT)?,
            epss: read("ARMOURY_STALE_AFTER_EPSS", DAILY_DEFAULT)?,
            cve_list: read("ARMOURY_STALE_AFTER_CVE_LIST", DAILY_DEFAULT)?,
            osv: read("ARMOURY_STALE_AFTER_OSV", DAILY_DEFAULT)?,
            end_of_life: read("ARMOURY_STALE_AFTER_END_OF_LIFE", DAILY_DEFAULT)?,
            bundle: read("ARMOURY_BUNDLE_STALE_AFTER", BUNDLE_DEFAULT)?,
        })
    }

    /// The limit of `feed` (a freshness name): air-gapped, imported data may be as old as the bundle.
    pub fn limit(&self, feed: &str, air_gapped: bool) -> Duration {
        if air_gapped {
            return self.bundle;
        }
        match feed {
            "vulnerability_db" => self.vulnerability_db,
            "kev" => self.kev,
            "epss" => self.epss,
            "cve_list" => self.cve_list,
            "osv" => self.osv,
            "end_of_life" => self.end_of_life,
            _ => self.bundle,
        }
    }
}

/// The vulnerability data by its DB `built` time; no current DB, or a failed update, is stale.
pub fn vulnerability_db(
    built: Option<Timestamp>,
    now: Timestamp,
    limit: Duration,
    failure: Option<&UpdateFailure>,
) -> models::FreshnessFeed {
    let stale = failure.is_some() || built.is_none_or(|at| older(at, now, limit));
    let mut feed = feed("vulnerability_db", built, stale);
    feed.reason = failure.map(|failure| failure.reason.clone());
    feed
}

/// Air-gapped only: the newest imported bundle by its creation time; none yet, a failed import or
/// one past `limit` is stale.
pub fn bundle(
    created: Option<Timestamp>,
    now: Timestamp,
    limit: Duration,
    failure: Option<&UpdateFailure>,
) -> models::FreshnessFeed {
    let stale = failure.is_some() || created.is_none_or(|at| older(at, now, limit));
    let mut feed = feed("bundle", created, stale);
    feed.reason = failure.map(|failure| failure.reason.clone());
    feed
}

/// The packages by the oldest connection's last enumeration; none yet is not stale.
pub fn sbom_index(
    oldest: Option<Timestamp>,
    now: Timestamp,
    interval: Duration,
) -> models::FreshnessFeed {
    let limit = interval.saturating_mul(SBOM_INDEX_INTERVALS);
    feed(
        "sbom_index",
        oldest,
        oldest.is_some_and(|at| older(at, now, limit)),
    )
}

/// An enrichment source by its last successful check, else its snapshot's retrieval; stale without a
/// snapshot (OSV: without a successful check), after a failed check, or `limit` after.
pub fn enrichment(
    name: &str,
    retrieved: Option<Timestamp>,
    check: &Check,
    now: Timestamp,
    limit: Duration,
) -> models::FreshnessFeed {
    let as_of = match retrieved {
        Some(retrieved) => Some(check.succeeded_at.map_or(retrieved, |at| at.max(retrieved))),
        // A fleet with no OSV advisory has nothing to write, so its successful check stands alone.
        None if name == "osv" => check.succeeded_at,
        None => None,
    };
    let stale = check.failure.is_some() || as_of.is_none_or(|at| older(at, now, limit));
    let mut feed = feed(name, as_of, stale);
    feed.reason = check.failure.as_ref().map(|failure| failure.reason.clone());
    feed
}

fn feed(name: &str, as_of: Option<Timestamp>, stale: bool) -> models::FreshnessFeed {
    let mut feed = models::FreshnessFeed::new(name.to_owned(), stale);
    feed.as_of = as_of;
    feed
}

/// True when more than `limit` passed from `at` to `now`.
fn older(at: Timestamp, now: Timestamp, limit: Duration) -> bool {
    SignedDuration::try_from(limit).is_ok_and(|limit| now.duration_since(at) > limit)
}

#[cfg(test)]
mod tests;
