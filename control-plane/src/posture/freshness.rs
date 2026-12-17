//! The stale rule of each source: its `as_of` against the answer's server time and its threshold.

use std::time::Duration;

use armoury_httpapi::models;
use jiff::{SignedDuration, Timestamp};

use crate::{enrichment::Check, feeds::UpdateFailure};

// TODO(Story 4.7): the thresholds become settings; these are its defaults.
/// Vulnerability data is stale 48 h after its DB was built when connected.
pub const VULNERABILITY_DB_CONNECTED: Duration = Duration::from_secs(48 * 3600);
/// An air-gapped DB arrives by bundle import, so it may be older before it is stale.
pub const VULNERABILITY_DB_AIR_GAPPED: Duration = Duration::from_secs(7 * 24 * 3600);
/// An enrichment source is stale 48 h after its last successful check when connected; air-gapped,
/// it arrives by bundle import like the DB, so the DB's air-gapped limit applies.
pub const ENRICHMENT_CONNECTED: Duration = Duration::from_secs(48 * 3600);
/// The package index is stale after this many missed re-enumerations.
pub const SBOM_INDEX_INTERVALS: u32 = 4;

/// The vulnerability data by its DB `built` time; no current DB, or a failed update, is stale.
pub fn vulnerability_db(
    built: Option<Timestamp>,
    now: Timestamp,
    air_gapped: bool,
    failure: Option<&UpdateFailure>,
) -> models::FreshnessFeed {
    let limit = limit(air_gapped, VULNERABILITY_DB_CONNECTED);
    let stale = failure.is_some() || built.is_none_or(|at| older(at, now, limit));
    let mut feed = feed("vulnerability_db", built, stale);
    feed.reason = failure.map(|failure| failure.reason.clone());
    feed
}

/// Air-gapped only: the newest imported bundle by its creation time; none yet, a failed import or
/// one past the air-gapped limit is stale.
pub fn bundle(
    created: Option<Timestamp>,
    now: Timestamp,
    failure: Option<&UpdateFailure>,
) -> models::FreshnessFeed {
    let stale =
        failure.is_some() || created.is_none_or(|at| older(at, now, VULNERABILITY_DB_AIR_GAPPED));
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
/// snapshot (OSV: without a successful check), after a failed check, or 48 h (7 days air-gapped) after.
pub fn enrichment(
    name: &str,
    retrieved: Option<Timestamp>,
    check: &Check,
    now: Timestamp,
    air_gapped: bool,
) -> models::FreshnessFeed {
    let limit = limit(air_gapped, ENRICHMENT_CONNECTED);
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

/// The connected limit, else the air-gapped one: imported data may be older before it is stale.
fn limit(air_gapped: bool, connected: Duration) -> Duration {
    if air_gapped {
        VULNERABILITY_DB_AIR_GAPPED
    } else {
        connected
    }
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
        assert!(
            vulnerability_db(built, now, false, None).stale,
            "48 h and 1 s"
        );
        assert!(!vulnerability_db(Some(at("2026-12-05T12:00:00Z")), now, false, None).stale);
        assert!(
            !vulnerability_db(built, now, true, None).stale,
            "air-gapped: 7 days"
        );
        assert!(vulnerability_db(Some(at("2026-11-30T11:59:59Z")), now, true, None).stale);
        let missing = vulnerability_db(None, now, true, None);
        assert!(
            missing.stale && missing.as_of.is_none(),
            "no DB: stale, no age"
        );
    }

    #[test]
    fn a_failed_update_makes_the_vulnerability_data_stale_with_its_reason() {
        let now = at("2026-12-07T12:00:00Z");
        let built = Some(at("2026-12-07T06:00:00Z"));
        assert!(!vulnerability_db(built, now, false, None).stale);
        let failure = UpdateFailure {
            at: at("2026-12-07T11:00:00Z"),
            reason: "the DB archive: its checksum sha256:00 is not the listing's sha256:11"
                .to_owned(),
        };
        let failed = vulnerability_db(built, now, false, Some(&failure));
        assert!(failed.stale, "fresh by age, but the update failed");
        assert_eq!(failed.as_of, built, "the DB that stays active");
        assert_eq!(failed.reason.as_deref(), Some(failure.reason.as_str()));
        assert_eq!(vulnerability_db(built, now, false, None).reason, None);
    }

    #[test]
    fn an_enrichment_source_is_stale_without_a_snapshot_after_a_failure_or_48_hours_or_7_days_air_gapped()
     {
        let now = at("2026-12-07T12:00:00Z");
        let retrieved = Some(at("2026-12-05T11:59:59Z"));
        let never = Check::default();
        assert!(
            enrichment("kev", retrieved, &never, now, false).stale,
            "48 h and 1 s"
        );
        let imported = Some(at("2026-11-30T12:00:00Z"));
        assert!(
            !enrichment("kev", imported, &never, now, true).stale,
            "air-gapped: exactly 7 days"
        );
        assert!(enrichment("kev", Some(at("2026-11-30T11:59:59Z")), &never, now, true).stale);
        assert!(
            enrichment("epss", None, &never, now, true).stale,
            "air-gapped, no snapshot"
        );
        let checked = Check {
            succeeded_at: Some(at("2026-12-07T06:00:00Z")),
            failure: None,
        };
        let fresh = enrichment("kev", retrieved, &checked, now, false);
        assert!(!fresh.stale, "an unchanged document checked 6 h ago");
        assert_eq!(
            fresh.as_of, checked.succeeded_at,
            "the last successful check"
        );
        let missing = enrichment("epss", None, &checked, now, false);
        assert!(missing.stale && missing.as_of.is_none(), "no snapshot");
        let nothing_to_write = enrichment("osv", None, &checked, now, false);
        assert!(
            !nothing_to_write.stale && nothing_to_write.as_of == checked.succeeded_at,
            "OSV without a snapshot: its last successful check"
        );
        assert!(enrichment("osv", None, &never, now, false).stale);
        let failed = Check {
            failure: Some(UpdateFailure {
                at: at("2026-12-07T11:00:00Z"),
                reason: "the download: it answered HTTP 500 Internal Server Error".to_owned(),
            }),
            ..checked
        };
        let refused = enrichment("epss", retrieved, &failed, now, false);
        assert!(refused.stale, "fresh by age, but the last check failed");
        assert_eq!(
            refused.reason.as_deref(),
            Some("the download: it answered HTTP 500 Internal Server Error")
        );
        assert_eq!(refused.feed, "epss");
    }

    #[test]
    fn a_bundle_is_stale_before_an_import_after_a_failure_or_7_days() {
        let now = at("2026-12-07T12:00:00Z");
        let none = bundle(None, now, None);
        assert!(none.stale && none.as_of.is_none(), "no import yet");
        assert!(
            !bundle(Some(at("2026-11-30T12:00:00Z")), now, None).stale,
            "exactly 7 days"
        );
        assert!(bundle(Some(at("2026-11-30T11:59:59Z")), now, None).stale);
        let failure = UpdateFailure {
            at: at("2026-12-07T11:00:00Z"),
            reason: "the bundle is signed by a key that this instance does not trust".to_owned(),
        };
        let failed = bundle(Some(at("2026-12-07T06:00:00Z")), now, Some(&failure));
        assert!(failed.stale);
        assert_eq!(failed.reason.as_deref(), Some(failure.reason.as_str()));
        assert_eq!(
            failed.as_of,
            Some(at("2026-12-07T06:00:00Z")),
            "the bundle that stays"
        );
        assert_eq!(failed.feed, "bundle");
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
