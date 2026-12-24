//! Unit tests of the stale-feed caveats: the age words, each feed's sentence, the failure and the
//! air-gapped bundle rule, and the `feed_missing` gaps.

use armoury_httpapi::models::{self, FeedName, GapKind};
use jiff::{SignedDuration, Timestamp};

use super::*;

fn now() -> Timestamp {
    "2026-12-07T12:00:00Z".parse().unwrap()
}

fn entry(feed: &str, age_hours: Option<i64>, failed: bool) -> models::FreshnessFeed {
    let mut entry = models::FreshnessFeed::new(feed.to_owned(), true);
    entry.as_of = age_hours.map(|hours| now() - SignedDuration::from_hours(hours));
    entry.reason = failed.then(|| "it answered HTTP 500".to_owned());
    entry
}

#[test]
fn ages_follow_the_web_rule() {
    for (seconds, words) in [
        (0, "1 min"),
        (59 * 60 + 59, "59 min"),
        (3_600, "1 h"),
        (48 * 3_600 - 1, "47 h"),
        (48 * 3_600, "2 days"),
        (3 * 86_400 + 5, "3 days"),
        (-30, "1 min"),
    ] {
        assert_eq!(age_words(seconds), words, "{seconds}");
    }
}

#[test]
fn each_feed_has_its_subject_and_consequence() {
    let stale = |feed| {
        stale_caveat(
            feed,
            Some(now() - SignedDuration::from_hours(72)),
            false,
            now(),
        )
    };
    assert_eq!(
        stale(FeedName::Kev).as_deref(),
        Some("The exploited list (KEV) is 3 days old, so Actively exploited may be out of date.")
    );
    assert_eq!(
        stale(FeedName::VulnerabilityDb).as_deref(),
        Some("The vulnerability data (Grype DB) is 3 days old, so new findings may be missing.")
    );
    assert_eq!(
        stale(FeedName::CveList).as_deref(),
        Some(
            "The CVE records (CVE List) are 3 days old, so descriptions and CVSS scores may be out of date."
        )
    );
    assert_eq!(
        stale(FeedName::Osv).as_deref(),
        Some(
            "The open source advisories (OSV) are 3 days old, so OSV advisories may be out of date."
        )
    );
    assert_eq!(
        stale(FeedName::EndOfLife).as_deref(),
        Some(
            "The end-of-life data (endoflife.date) is 3 days old, so end-of-life dates may be out of date."
        )
    );
    assert_eq!(
        stale_caveat(FeedName::EndOfLife, Some(now()), true, now()).as_deref(),
        Some(
            "The last update of the end-of-life data (endoflife.date) failed, so end-of-life dates may be out of date."
        )
    );
    assert_eq!(
        stale_caveat(FeedName::Epss, Some(now()), true, now()).as_deref(),
        Some(
            "The last update of the exploit prediction (EPSS) failed, so EPSS scores may be out of date."
        )
    );
    assert_eq!(
        stale_caveat(FeedName::Bundle, Some(now()), true, now()).as_deref(),
        Some(
            "The last import of the offline update (feed bundle) failed, so findings and their details may be out of date."
        )
    );
    assert_eq!(
        stale_caveat(FeedName::Kev, None, false, now()),
        None,
        "never loaded"
    );
}

#[test]
fn connected_each_stale_feed_gets_its_own_caveat_and_the_index_none() {
    let mut freshness = [
        entry("vulnerability_db", Some(1), false),
        entry("sbom_index", Some(5), false),
        entry("kev", Some(72), false),
        entry("epss", Some(1), true),
        entry("cve_list", None, false),
    ];
    freshness[0].stale = false;
    let missing = mark_stale(&mut freshness, now(), false);
    assert_eq!(missing, [FeedName::CveList]);
    let written: Vec<_> = freshness
        .iter()
        .map(|entry| entry.caveat.is_some())
        .collect();
    assert_eq!(written, [false, false, true, true, false]);
}

#[test]
fn air_gapped_a_stale_bundle_caveat_replaces_the_feeds() {
    let mut freshness = [
        entry("vulnerability_db", Some(200), false),
        entry("kev", Some(200), false),
        entry("bundle", Some(200), false),
    ];
    mark_stale(&mut freshness, now(), true);
    let written: Vec<_> = freshness
        .iter()
        .map(|entry| entry.caveat.is_some())
        .collect();
    assert_eq!(written, [false, false, true]);
    // A fresh bundle with an old feed inside: the feed speaks for itself.
    freshness[2].stale = false;
    freshness[2].caveat = None;
    mark_stale(&mut freshness, now(), true);
    let written: Vec<_> = freshness
        .iter()
        .map(|entry| entry.caveat.is_some())
        .collect();
    assert_eq!(written, [true, true, false]);
}

#[test]
fn feed_missing_gaps_skip_a_db_without_scans_and_air_gapped_name_only_the_bundle() {
    let feeds = |gaps: Vec<models::PostureGap>| -> Vec<_> {
        gaps.iter()
            .map(|gap| {
                assert_eq!((gap.kind, gap.count), (GapKind::FeedMissing, 0));
                gap.feed
            })
            .collect()
    };
    let missing = [FeedName::VulnerabilityDb, FeedName::Osv];
    assert_eq!(
        feeds(missing_gaps(&missing, &[])),
        [Some(FeedName::VulnerabilityDb), Some(FeedName::Osv)]
    );
    let no_database = [models::PostureGap::new(GapKind::NoDatabase, 3)];
    assert_eq!(
        feeds(missing_gaps(&missing, &no_database)),
        [Some(FeedName::Osv)]
    );
    let air_gapped = [FeedName::VulnerabilityDb, FeedName::Kev, FeedName::Bundle];
    assert_eq!(
        feeds(missing_gaps(&air_gapped, &[])),
        [Some(FeedName::Bundle)]
    );
}

#[test]
fn a_never_loaded_feed_whose_update_failed_says_so_without_the_reason() {
    let coverage = models::Coverage::new(0, 0, 0, 0, 0, 0, 0);
    let gap = |feed| {
        let mut gap = models::PostureGap::new(GapKind::FeedMissing, 0);
        gap.feed = Some(feed);
        gap
    };
    let gaps = [
        gap(FeedName::Kev),
        gap(FeedName::Osv),
        gap(FeedName::Bundle),
    ];
    let freshness = [
        entry("kev", None, true),
        entry("osv", None, false),
        entry("bundle", None, true),
    ];
    let written = caveats(&coverage, &gaps, &freshness, &[], "none");
    assert_eq!(
        written,
        [
            "No KEV catalogue is present, so no finding is marked actively exploited. Its last update failed.",
            "No OSV records are present, so no finding shows its OSV advisory.",
            "No feed bundle has been imported: import a feed bundle to load the vulnerability data and its enrichment. Its last import failed.",
        ]
    );
    assert!(written.iter().all(|caveat| !caveat.contains("HTTP 500")));
}
