//! Unit tests of the posture's enrichment parts (Stories 4.3, 4.4): KEV, EPSS, CVE List and OSV
//! freshness, sources and caveats.

use super::tests::{DB, NOW_US, air_gapped, checked, connected};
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
async fn a_missing_snapshot_is_a_gap_and_an_old_one_a_plain_caveat() {
    let mut facts = checked(DB, 2);
    facts
        .snapshots
        .retain(|snapshot| snapshot.source == "epss" || snapshot.source == "osv");
    facts.snapshots[0].retrieved_us = NOW_US - 73 * HOUR_US;
    let posture = connected(&facts);
    let stale: Vec<_> = posture.provenance.freshness[2..]
        .iter()
        .map(|feed| (feed.feed.as_str(), feed.stale, feed.caveat.clone()))
        .collect();
    let old = "The exploit prediction (EPSS) is 3 days old, so EPSS scores may be out of date.";
    assert_eq!(
        stale,
        [
            ("kev", true, None),
            ("epss", true, Some(old.to_owned())),
            ("cve_list", true, None),
            ("osv", false, None)
        ]
    );
    let gaps: Vec<_> = posture
        .gaps
        .iter()
        .map(|gap| (gap.kind, gap.count, gap.feed))
        .collect();
    assert_eq!(
        gaps,
        [
            (GapKind::FeedMissing, 0, Some(models::FeedName::Kev)),
            (GapKind::FeedMissing, 0, Some(models::FeedName::CveList))
        ]
    );
    assert_eq!(
        posture.provenance.caveats,
        [
            "No KEV catalogue is present, so no finding is marked actively exploited.",
            "No CVE List records are present, so no finding shows its CNA description or CVSS.",
            old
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
fn a_failed_check_gives_a_plain_caveat_and_keeps_its_reason_apart() {
    let now = time(NOW_US).unwrap();
    let failure = feeds::UpdateFailure {
        at: "2026-12-07T11:00:00Z".parse().unwrap(),
        reason: "the document is not valid: its count 3 is not its 2 entries, or not above 0"
            .to_owned(),
    };
    let mut check = Check::default();
    check.fail(failure.clone());
    let retrieved = Some(time(NOW_US - HOUR_US).unwrap());
    let limit = freshness::DAILY_DEFAULT;
    let mut freshness = [
        freshness::enrichment("kev", retrieved, &check, now, limit),
        freshness::enrichment("epss", None, &check, now, limit),
        freshness::enrichment("cve_list", retrieved, &check, now, limit),
        freshness::enrichment("osv", None, &Check::default(), now, limit),
    ];
    assert!(freshness.iter().all(|feed| feed.stale));
    let missing = caveats::mark_stale(&mut freshness, now, false);
    assert_eq!(
        missing,
        [models::FeedName::Epss, models::FeedName::Osv],
        "never loaded: a gap, no caveat"
    );
    let coverage = models::Coverage::new(0, 0, 0, 0, 0, 0, 0);
    let caveats = caveats::caveats(&coverage, &[], &freshness, &[], "");
    assert_eq!(
        caveats,
        [
            "The last update of the exploited list (KEV) failed, so Actively exploited may be out of date.",
            "The last update of the CVE records (CVE List) failed, so descriptions and CVSS scores may be out of date."
        ]
    );
    assert_eq!(freshness[0].caveat.as_deref(), Some(caveats[0].as_str()));
    assert_eq!(
        freshness[0].reason.as_deref(),
        Some(failure.reason.as_str())
    );
}

#[tokio::test]
async fn air_gapped_a_stale_bundle_speaks_for_its_feeds() {
    let day = 24 * HOUR_US;
    let mut facts = checked(DB, 2);
    for snapshot in &mut facts.snapshots {
        snapshot.retrieved_us = NOW_US - 9 * day;
    }
    let old = air_gapped(facts, Some(9 * day));
    let caveats: Vec<_> = old
        .provenance
        .freshness
        .iter()
        .filter_map(|feed| feed.caveat.clone())
        .collect();
    let bundle = "The offline update (feed bundle) is 9 days old, so findings and their details may be out of date.";
    assert_eq!(caveats, [bundle], "one caveat, for the bundle");
    assert_eq!(old.provenance.caveats, [bundle]);
    assert!(old.gaps.is_empty());

    let none = air_gapped(checked(DB, 0), None);
    let gaps: Vec<_> = none.gaps.iter().map(|gap| (gap.kind, gap.feed)).collect();
    assert_eq!(
        gaps,
        [(GapKind::FeedMissing, Some(models::FeedName::Bundle))]
    );
}
