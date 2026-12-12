//! Unit tests of the posture's enrichment parts (Stories 4.3, 4.4): KEV, EPSS, CVE List and OSV
//! freshness, sources and caveats.

use super::tests::{DB, NOW_US, checked, connected};
use super::*;
use enrichment::Check;

const HOUR_US: i64 = 3_600_000_000;

#[tokio::test]
async fn current_snapshots_are_fresh_sources_for_every_checked_artifact() {
    let posture = connected(&checked(DB, 2));
    let feeds: Vec<_> = posture
        .provenance
        .freshness
        .iter()
        .map(|feed| (feed.feed.as_str(), feed.stale, feed.as_of.is_some()))
        .collect();
    assert_eq!(
        feeds,
        [
            ("vulnerability_db", false, true),
            ("sbom_index", false, true),
            ("kev", false, true),
            ("epss", false, true),
            ("cve_list", false, true),
            ("osv", false, true)
        ]
    );
    let retrieved = time(NOW_US - HOUR_US).unwrap();
    let sources: Vec<_> = posture
        .provenance
        .sources
        .iter()
        .filter(|source| source.name != "grype_db")
        .map(|source| {
            (
                source.name.as_str(),
                source.version.as_str(),
                source.count,
                source.at,
            )
        })
        .collect();
    assert_eq!(
        sources,
        [
            ("kev", "2026.12.06", 2, Some(retrieved)),
            ("epss", "2026.12.06", 2, Some(retrieved)),
            ("cve_list", "2026.12.06", 2, Some(retrieved)),
            ("osv", "2026.12.06", 2, Some(retrieved))
        ]
    );
}

#[tokio::test]
async fn a_missing_or_old_snapshot_is_stale_with_a_caveat() {
    let mut facts = checked(DB, 2);
    facts
        .snapshots
        .retain(|snapshot| snapshot.source == "epss" || snapshot.source == "osv");
    facts.snapshots[0].retrieved_us = NOW_US - 49 * HOUR_US;
    let posture = connected(&facts);
    let stale: Vec<_> = posture.provenance.freshness[2..]
        .iter()
        .map(|feed| (feed.feed.as_str(), feed.stale, feed.reason.clone()))
        .collect();
    assert_eq!(
        stale,
        [
            ("kev", true, None),
            ("epss", true, None),
            ("cve_list", true, None),
            ("osv", false, None)
        ]
    );
    assert_eq!(
        posture.provenance.caveats,
        [
            "No KEV catalogue is present, so no issue is marked actively exploited.".to_owned(),
            format!(
                "The EPSS scores were last checked at {}, past its freshness threshold.",
                time(NOW_US - 49 * HOUR_US).unwrap()
            ),
            "No CVE List records are present, so no issue shows its CNA description or CVSS."
                .to_owned()
        ]
    );
    assert!(
        !posture
            .provenance
            .sources
            .iter()
            .any(|source| source.name == "kev"),
        "no KEV source without a snapshot"
    );
}

#[test]
fn a_failed_check_names_its_reason_and_the_snapshot_that_stays_active() {
    let now = time(NOW_US).unwrap();
    let failure = feeds::UpdateFailure {
        at: "2026-12-07T11:00:00Z".parse().unwrap(),
        reason: "the document is not valid: its count 3 is not its 2 entries, or not above 0"
            .to_owned(),
    };
    let check = Check {
        succeeded_at: None,
        failure: Some(failure.clone()),
    };
    let retrieved = Some(time(NOW_US - HOUR_US).unwrap());
    let freshness = [
        freshness::enrichment("kev", retrieved, &check, now, false),
        freshness::enrichment("epss", None, &check, now, false),
        freshness::enrichment("cve_list", retrieved, &check, now, false),
        freshness::enrichment("osv", None, &Check::default(), now, false),
    ];
    assert!(freshness.iter().all(|feed| feed.stale));
    let coverage = models::Coverage::new(0, 0, 0, 0, 0, 0, 0);
    let database = caveats::Database {
        current: Some(DB),
        missing: "",
        failure: None,
    };
    let enriched = [
        caveats::Enriched {
            feed: "kev",
            version: Some("2026.12.06"),
            failure: Some(&failure),
        },
        caveats::Enriched {
            feed: "epss",
            version: None,
            failure: Some(&failure),
        },
        caveats::Enriched {
            feed: "cve_list",
            version: Some("2026-12-11"),
            failure: Some(&failure),
        },
        caveats::Enriched {
            feed: "osv",
            version: None,
            failure: None,
        },
    ];
    let caveats = caveats::caveats(&coverage, &[], &freshness, &[], &database, &enriched);
    assert_eq!(
        caveats,
        [
            format!(
                "The KEV catalogue update failed at 2026-12-07T11:00:00Z: {}; 2026.12.06 stays active.",
                failure.reason
            ),
            format!(
                "The EPSS scores update failed at 2026-12-07T11:00:00Z: {}; none is active yet.",
                failure.reason
            ),
            format!(
                "The CVE List records update failed at 2026-12-07T11:00:00Z: {}; 2026-12-11 stays active.",
                failure.reason
            ),
            "No OSV records are present, so no issue shows its OSV advisory.".to_owned()
        ]
    );
}
