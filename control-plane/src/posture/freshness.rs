//! The stale rule of each source: its `as_of` against the answer's server time and its threshold.

use std::time::Duration;

use armoury_httpapi::models;
use jiff::{SignedDuration, Timestamp};

// TODO(Story 4.7): the thresholds become settings; these are its defaults.
/// Vulnerability data is stale 48 h after its DB was built when connected.
pub const VULNERABILITY_DB_CONNECTED: Duration = Duration::from_secs(48 * 3600);
/// An air-gapped DB arrives by bundle import, so it may be older before it is stale.
pub const VULNERABILITY_DB_AIR_GAPPED: Duration = Duration::from_secs(7 * 24 * 3600);
/// The package index is stale after this many missed re-enumerations.
pub const SBOM_INDEX_INTERVALS: u32 = 4;

/// The vulnerability data by its DB `built` time; no current DB is stale, with no age.
pub fn vulnerability_db(
    built: Option<Timestamp>,
    now: Timestamp,
    air_gapped: bool,
) -> models::FreshnessFeed {
    let limit = if air_gapped {
        VULNERABILITY_DB_AIR_GAPPED
    } else {
        VULNERABILITY_DB_CONNECTED
    };
    feed(
        "vulnerability_db",
        built,
        built.is_none_or(|at| older(at, now, limit)),
    )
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
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn vulnerability_data_is_stale_after_48_hours_or_7_days_air_gapped() {
        let now = at("2026-12-07T12:00:00Z");
        let built = Some(at("2026-12-05T11:59:59Z"));
        assert!(vulnerability_db(built, now, false).stale, "48 h and 1 s");
        assert!(!vulnerability_db(Some(at("2026-12-05T12:00:00Z")), now, false).stale);
        assert!(
            !vulnerability_db(built, now, true).stale,
            "air-gapped: 7 days"
        );
        assert!(vulnerability_db(Some(at("2026-11-30T11:59:59Z")), now, true).stale);
        let missing = vulnerability_db(None, now, true);
        assert!(
            missing.stale && missing.as_of.is_none(),
            "no DB: stale, no age"
        );
    }

    #[test]
    fn packages_are_stale_after_four_intervals_and_never_before_a_first_enumeration() {
        let now = at("2026-12-07T12:00:00Z");
        let interval = Duration::from_secs(15 * 60);
        assert!(
            !sbom_index(Some(at("2026-12-07T11:00:00Z")), now, interval).stale,
            "exactly 1 h"
        );
        assert!(sbom_index(Some(at("2026-12-07T10:59:59Z")), now, interval).stale);
        assert!(!sbom_index(None, now, interval).stale);
        assert_eq!(sbom_index(None, now, interval).feed, "sbom_index");
    }
}
