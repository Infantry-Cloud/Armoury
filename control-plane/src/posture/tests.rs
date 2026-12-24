//! Unit tests of the posture answer: gap order and sources, the current DB, caveats and the estimate.

use std::path::PathBuf;

use super::*;
use store::{Counts, Failing, Snapshot, Version};

fn feeds(air_gapped: bool) -> feeds::Feeds {
    let dir = std::env::temp_dir().join(format!("armoury-posture-{}", uuid::Uuid::now_v7()));
    let pool = PgPool::connect_lazy("postgres://localhost/none").unwrap();
    feeds::Feeds::open(&dir, PathBuf::from("grype"), air_gapped, pool).unwrap()
}

pub(super) fn enrichment() -> enrichment::Enrichment {
    enrichment::Enrichment::new(PgPool::connect_lazy("postgres://localhost/none").unwrap())
}

fn part(state: &str, url: &str, count: i64) -> GapPart {
    GapPart {
        state: state.to_owned(),
        connection_id: uuid::Uuid::now_v7(),
        url: url.to_owned(),
        count,
    }
}

pub(super) const NOW_US: i64 = 1_796_644_800_000_000;

/// The answer with the default thresholds and a 15 min re-enumeration.
fn answer_on(facts: &Facts, current: Option<&str>, feeds: &feeds::Feeds) -> models::Posture {
    answer_with(facts, current, feeds, &freshness::Thresholds::default())
}

fn answer_with(
    facts: &Facts,
    current: Option<&str>,
    feeds: &feeds::Feeds,
    thresholds: &freshness::Thresholds,
) -> models::Posture {
    answer(
        facts,
        current,
        current.and_then(feeds::built),
        &Settings {
            feeds,
            enrichment: &enrichment(),
            reenumerate: Duration::from_secs(900),
            agents: &agents(),
            thresholds,
        },
    )
    .unwrap()
}

fn agents() -> agentgw::Config {
    agentgw::Config {
        listen: ([127, 0, 0, 1], 0).into(),
        certificate_lifetime: Duration::from_secs(3600),
        token_lifetime: Duration::from_secs(3600),
        stale_after: Duration::from_secs(300),
        disconnected_after: Duration::from_secs(3600),
        operator: None,
    }
}

#[tokio::test]
async fn gaps_name_the_biggest_source_and_follow_the_state_order() {
    let facts = Facts {
        counts: Counts {
            now_us: NOW_US,
            connections: 2,
            in_scope: 10,
            waiting: 4,
            unsupported: 3,
            ..Counts::default()
        },
        gaps: vec![
            part("unsupported", "https://b.example", 1),
            part("waiting", "https://a.example", 1),
            part("unsupported", "https://a.example", 2),
            part("waiting", "https://b.example", 3),
        ],
        media_types: vec!["application/vnd.cncf.helm.config.v1+json".to_owned()],
        failing: vec![Failing {
            connection_id: uuid::Uuid::now_v7(),
            url: "https://down.example".to_owned(),
            since_us: Some(NOW_US - 3_600_000_000),
            count: 5,
        }],
        estimate_seconds: Some(7_199.6),
        ..Facts::default()
    };
    let posture = answer_on(&facts, None, &feeds(true));
    let kinds: Vec<_> = posture
        .gaps
        .iter()
        .map(|gap| (gap.kind, gap.count, gap.feed))
        .collect();
    // Air-gapped before the first import: one `feed_missing` gap names the bundle, after the state gaps.
    assert_eq!(
        kinds,
        [
            (GapKind::Waiting, 4, None),
            (GapKind::Unsupported, 3, None),
            (GapKind::FeedMissing, 0, Some(models::FeedName::Bundle)),
            (GapKind::Unreachable, 5, None)
        ]
    );
    let source = |index: usize| {
        posture.gaps[index]
            .source
            .as_ref()
            .map(|source| (source.url.as_str(), source.count))
    };
    assert_eq!(source(0), Some(("https://b.example", 3)));
    assert_eq!(source(1), Some(("https://a.example", 2)));
    assert_eq!(posture.gaps[1].media_types.as_ref().map(Vec::len), Some(1));
    assert!(posture.gaps[3].since.is_some());
    assert!(posture.checking.active);
    assert_eq!(posture.checking.estimate_seconds, Some(7_200));
    // No DB and no snapshot: every feed is stale, and the bundle's gap speaks for them all.
    assert!(
        posture
            .provenance
            .freshness
            .iter()
            .all(|feed| feed.caveat.is_none())
    );
    assert!(posture.provenance.freshness[0].stale);
    assert_eq!(
        posture.provenance.caveats.len(),
        4,
        "one per gap: {:?}",
        posture.provenance.caveats
    );
    assert!(posture.provenance.caveats[2].contains("import a feed bundle"));
}

pub(super) fn checked(db_version: &str, count: i64) -> Facts {
    Facts {
        counts: Counts {
            now_us: NOW_US,
            connections: 1,
            oldest_success_us: Some(NOW_US - 60_000_000),
            in_scope: count,
            sbomd: count,
            scanned: count,
            ..Counts::default()
        },
        versions: vec![Version {
            name: "grype_db".to_owned(),
            version: db_version.to_owned(),
            count,
            at_us: Some(NOW_US),
        }],
        current_db_at_us: Some(NOW_US),
        estimate_seconds: Some(60.0),
        snapshots: ["kev", "epss", "cve_list", "osv"]
            .map(|source| Snapshot {
                source: source.to_owned(),
                version: "2026.12.06".to_owned(),
                retrieved_us: NOW_US - 3_600_000_000,
            })
            .into(),
        ..Facts::default()
    }
}

pub(super) const DB: &str = "v6.1.10_2026-12-07T06:20:24Z";

pub(super) fn connected(facts: &Facts) -> models::Posture {
    answer_on(facts, Some(DB), &feeds(false))
}

/// Air-gapped with the current DB and a bundle created `bundle_age_us` before now.
pub(super) fn air_gapped(mut facts: Facts, bundle_age_us: Option<i64>) -> models::Posture {
    facts.counts.newest_bundle_us = bundle_age_us.map(|age| NOW_US - age);
    answer_on(&facts, Some(DB), &feeds(true))
}

#[tokio::test]
async fn scans_on_an_older_db_give_one_caveat_and_the_current_db_is_listed() {
    let posture = connected(&checked("v6.1.10_2026-12-06T06:20:24Z", 2));
    assert_eq!(
        posture.provenance.caveats,
        ["2 artifacts were scanned with an older vulnerability database than the current one."]
    );
    assert!(posture.gaps.is_empty());
    assert!(!posture.checking.active);
    assert_eq!(
        posture.checking.estimate_seconds, None,
        "no estimate when idle"
    );
    let dbs: Vec<_> = posture
        .provenance
        .sources
        .iter()
        .filter(|source| source.name == "grype_db")
        .map(|source| (source.version.as_str(), source.count, source.current))
        .collect();
    assert_eq!(
        dbs,
        [
            ("v6.1.10_2026-12-06T06:20:24Z", 2, Some(false)),
            (DB, 0, Some(true))
        ]
    );
}

#[tokio::test]
async fn a_complete_answer_on_the_current_db_has_no_caveats() {
    let posture = connected(&checked(DB, 2));
    assert_eq!(posture.provenance.caveats, Vec::<String>::new());
    // The DB, then the KEV, EPSS, CVE List and OSV snapshots that every checked artifact's issues join.
    assert_eq!(posture.provenance.sources.len(), 5);
    assert_eq!(posture.provenance.sources[0].current, Some(true));
}

#[tokio::test]
async fn a_waiting_run_keeps_checking_active() {
    // Story 4.2: every piece of software is checked, but a re-evaluation still rescans 3 of them.
    let waiting = Facts {
        reevaluating: Some(3),
        ..checked(DB, 2)
    };
    let posture = connected(&waiting);
    assert!(posture.checking.active, "the backlog is surfaced");
    assert_eq!(posture.checking.reevaluating, Some(3));
    assert_eq!(posture.checking.estimate_seconds, Some(60));
    // The run's last tick: nothing left to rescan, the run not yet finished.
    let finishing = connected(&Facts {
        reevaluating: Some(0),
        ..checked(DB, 2)
    });
    assert!(finishing.checking.active);
    let idle = connected(&checked(DB, 2));
    assert!(!idle.checking.active);
    assert_eq!(idle.checking.reevaluating, None);
}

#[test]
fn a_failed_update_gives_one_plain_caveat_in_freshness_and_caveats() {
    let failure = feeds::UpdateFailure {
        at: "2026-12-07T11:00:00Z".parse().unwrap(),
        reason: "the DB listing: it answered HTTP 503 Service Unavailable".to_owned(),
    };
    let now = time(NOW_US).unwrap();
    let mut freshness = [freshness::vulnerability_db(
        feeds::built(DB),
        now,
        freshness::DAILY_DEFAULT,
        Some(&failure),
    )];
    assert!(caveats::mark_stale(&mut freshness, now, false).is_empty());
    let coverage = models::Coverage::new(0, 0, 0, 0, 0, 0, 0);
    let caveats = caveats::caveats(&coverage, &[], &freshness, &[], "");
    let sentence = "The last update of the vulnerability data (Grype DB) failed, so new findings may be missing.";
    assert_eq!(caveats, [sentence]);
    assert_eq!(freshness[0].caveat.as_deref(), Some(sentence));
    assert_eq!(
        freshness[0].reason.as_deref(),
        Some(failure.reason.as_str()),
        "the reason stays apart"
    );
}

#[tokio::test]
async fn with_a_current_db_no_database_scans_are_waiting() {
    let connection_id = uuid::Uuid::now_v7();
    let mut facts = checked(DB, 1);
    facts.counts.in_scope = 4;
    facts.counts.no_database = 2;
    facts.counts.waiting = 1;
    facts.gaps = ["no_database", "waiting", "no_database"]
        .iter()
        .zip([2, 1, 0])
        .map(|(state, count)| GapPart {
            state: (*state).to_owned(),
            connection_id,
            url: "https://a.example".to_owned(),
            count,
        })
        .collect();
    let posture = connected(&facts);
    assert_eq!(posture.provenance.coverage.no_database, 0);
    assert_eq!(posture.provenance.coverage.waiting, 3);
    assert!(posture.checking.active);
    let gaps: Vec<_> = posture
        .gaps
        .iter()
        .map(|gap| (gap.kind, gap.count, gap.source.as_ref().map(|s| s.count)))
        .collect();
    assert_eq!(gaps, [(GapKind::Waiting, 3, Some(3))]);
}

#[tokio::test]
async fn no_db_with_software_waiting_adds_no_feed_missing_gap() {
    let mut facts = checked(DB, 0);
    facts.counts.in_scope = 1;
    facts.counts.no_database = 1;
    facts.gaps = vec![part("no_database", "https://a.example", 1)];
    let posture = answer_on(&facts, None, &feeds(false));
    let kinds: Vec<_> = posture.gaps.iter().map(|gap| gap.kind).collect();
    assert_eq!(
        kinds,
        [GapKind::NoDatabase],
        "no_database already names the missing DB"
    );
    let empty = answer_on(&checked(DB, 0), None, &feeds(false));
    let missing: Vec<_> = empty.gaps.iter().map(|gap| (gap.kind, gap.feed)).collect();
    assert_eq!(
        missing,
        [(
            GapKind::FeedMissing,
            Some(models::FeedName::VulnerabilityDb)
        )]
    );
    assert_eq!(
        empty.provenance.caveats,
        [
            "No vulnerability database is present: no vulnerability database yet — the download has not finished."
        ]
    );
}

fn cluster(name: &str, state: &str, quiet_s: Option<i64>) -> agentgw::Cluster {
    agentgw::Cluster {
        id: uuid::Uuid::now_v7(),
        name: name.to_owned(),
        state: state.to_owned(),
        generation: 1,
        created_us: NOW_US,
        revoked_us: None,
        last_seen_us: quiet_s.map(|quiet| NOW_US - quiet * 1_000_000),
        quiet_us: quiet_s.map(|quiet| quiet * 1_000_000),
        transport: None,
    }
}

#[tokio::test]
async fn runtime_coverage_counts_enrolled_clusters_and_gaps_follow_unreachable() {
    let quiet = cluster("prod-eu-west", "enrolled", Some(2 * 3600));
    let silent = cluster("new", "enrolled", None);
    let mut facts = checked(DB, 1);
    facts.failing = vec![Failing {
        connection_id: uuid::Uuid::now_v7(),
        url: "https://down.example".to_owned(),
        since_us: None,
        count: 1,
    }];
    facts.runtime = Some(runtime::Facts {
        copies: [(quiet.id, 4)].into_iter().collect(),
        clusters: vec![
            cluster("dev", "enrolled", Some(30)),
            quiet,
            cluster("edge", "enrolled", Some(600)),
            silent,
            cluster("pending", "pending", None),
            cluster("old", "revoked", Some(30)),
        ],
        digests: runtime::Digests {
            matched: 3,
            unmatched: 2,
            unresolved: 1,
        },
    });
    let posture = connected(&facts);
    let runtime = posture.provenance.coverage.runtime.as_ref().unwrap();
    let counted = (runtime.reporting, runtime.stale, runtime.disconnected);
    assert_eq!(counted, (1, 1, 2), "pending and revoked are not counted");
    assert_eq!(
        (runtime.running, runtime.matched, runtime.unmatched),
        (5, 3, 2)
    );
    let gaps: Vec<_> = posture
        .gaps
        .iter()
        .map(|gap| {
            let name = gap.cluster.as_ref().map(|cluster| cluster.name.as_str());
            (gap.kind, gap.count, name, gap.since.is_some())
        })
        .collect();
    assert_eq!(
        gaps,
        [
            (GapKind::Unreachable, 1, None, false),
            (GapKind::NotReporting, 4, Some("prod-eu-west"), true),
            (GapKind::NotReporting, 0, Some("edge"), true),
            (GapKind::NotReporting, 0, Some("new"), false),
            (GapKind::Unmatched, 2, None, false),
        ]
    );
    let caveats = &posture.provenance.caveats;
    assert!(caveats[1].starts_with("The cluster prod-eu-west has not reported since 2026-"));
    assert!(caveats[1].ends_with("; its 4 running containers are as of then."));
    assert_eq!(caveats[3], "The cluster new has not reported yet.");
    assert_eq!(
        caveats[4..],
        [
            "2 running image digests match no image from a connected source.",
            "1 running container has no image digest, so it matches no software."
        ]
    );
}

#[tokio::test]
async fn before_any_report_the_answer_has_no_runtime() {
    let posture = connected(&checked(DB, 2));
    assert!(posture.provenance.coverage.runtime.is_none());
}

#[tokio::test]
async fn each_feed_follows_its_own_threshold() {
    let mut facts = checked(DB, 2);
    for snapshot in &mut facts.snapshots {
        snapshot.retrieved_us = NOW_US - 2 * 3_600_000_000;
    }
    let thresholds = freshness::Thresholds {
        kev: Duration::from_secs(3_600),
        ..freshness::Thresholds::default()
    };
    let posture = answer_with(&facts, Some(DB), &feeds(false), &thresholds);
    let stale: Vec<_> = (posture.provenance.freshness.iter())
        .filter(|feed| feed.stale)
        .map(|feed| feed.feed.as_str())
        .collect();
    assert_eq!(stale, ["kev"], "the other feeds keep the 48 h default");
    let kev = "The exploited list (KEV) is 2 h old, so Actively exploited may be out of date.";
    assert_eq!(posture.provenance.freshness[2].caveat.as_deref(), Some(kev));
    assert_eq!(posture.provenance.caveats, [kev]);
}
