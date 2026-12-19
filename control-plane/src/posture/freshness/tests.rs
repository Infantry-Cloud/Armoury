//! Unit tests of the stale rules and the threshold settings.

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn vulnerability_data_is_stale_after_48_hours_or_7_days_air_gapped() {
    let now = at("2026-12-07T12:00:00Z");
    let built = Some(at("2026-12-05T11:59:59Z"));
    assert!(
        vulnerability_db(built, now, DAILY_DEFAULT, None).stale,
        "48 h and 1 s"
    );
    assert!(!vulnerability_db(Some(at("2026-12-05T12:00:00Z")), now, DAILY_DEFAULT, None).stale);
    assert!(
        !vulnerability_db(built, now, BUNDLE_DEFAULT, None).stale,
        "air-gapped: 7 days"
    );
    assert!(vulnerability_db(Some(at("2026-11-30T11:59:59Z")), now, BUNDLE_DEFAULT, None).stale);
    let missing = vulnerability_db(None, now, BUNDLE_DEFAULT, None);
    assert!(
        missing.stale && missing.as_of.is_none(),
        "no DB: stale, no age"
    );
}

#[test]
fn a_failed_update_makes_the_vulnerability_data_stale_with_its_reason() {
    let now = at("2026-12-07T12:00:00Z");
    let built = Some(at("2026-12-07T06:00:00Z"));
    assert!(!vulnerability_db(built, now, DAILY_DEFAULT, None).stale);
    let failure = UpdateFailure {
        at: at("2026-12-07T11:00:00Z"),
        reason: "the DB archive: its checksum sha256:00 is not the listing's sha256:11".to_owned(),
    };
    let failed = vulnerability_db(built, now, DAILY_DEFAULT, Some(&failure));
    assert!(failed.stale, "fresh by age, but the update failed");
    assert_eq!(failed.as_of, built, "the DB that stays active");
    assert_eq!(failed.reason.as_deref(), Some(failure.reason.as_str()));
    assert_eq!(
        vulnerability_db(built, now, DAILY_DEFAULT, None).reason,
        None
    );
}

#[test]
fn an_enrichment_source_is_stale_without_a_snapshot_after_a_failure_or_48_hours_or_7_days_air_gapped()
 {
    let now = at("2026-12-07T12:00:00Z");
    let retrieved = Some(at("2026-12-05T11:59:59Z"));
    let never = Check::default();
    assert!(
        enrichment("kev", retrieved, &never, now, DAILY_DEFAULT).stale,
        "48 h and 1 s"
    );
    let imported = Some(at("2026-11-30T12:00:00Z"));
    assert!(
        !enrichment("kev", imported, &never, now, BUNDLE_DEFAULT).stale,
        "air-gapped: exactly 7 days"
    );
    assert!(
        enrichment(
            "kev",
            Some(at("2026-11-30T11:59:59Z")),
            &never,
            now,
            BUNDLE_DEFAULT
        )
        .stale
    );
    assert!(
        enrichment("epss", None, &never, now, BUNDLE_DEFAULT).stale,
        "air-gapped, no snapshot"
    );
    let checked = Check {
        succeeded_at: Some(at("2026-12-07T06:00:00Z")),
        ..Check::default()
    };
    let fresh = enrichment("kev", retrieved, &checked, now, DAILY_DEFAULT);
    assert!(!fresh.stale, "an unchanged document checked 6 h ago");
    assert_eq!(
        fresh.as_of, checked.succeeded_at,
        "the last successful check"
    );
    let missing = enrichment("epss", None, &checked, now, DAILY_DEFAULT);
    assert!(missing.stale && missing.as_of.is_none(), "no snapshot");
    let nothing_to_write = enrichment("osv", None, &checked, now, DAILY_DEFAULT);
    assert!(
        !nothing_to_write.stale && nothing_to_write.as_of == checked.succeeded_at,
        "OSV without a snapshot: its last successful check"
    );
    assert!(enrichment("osv", None, &never, now, DAILY_DEFAULT).stale);
    let failed = Check {
        failure: Some(UpdateFailure {
            at: at("2026-12-07T11:00:00Z"),
            reason: "the download: it answered HTTP 500 Internal Server Error".to_owned(),
        }),
        ..checked
    };
    let refused = enrichment("epss", retrieved, &failed, now, DAILY_DEFAULT);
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
    let none = bundle(None, now, BUNDLE_DEFAULT, None);
    assert!(none.stale && none.as_of.is_none(), "no import yet");
    assert!(
        !bundle(Some(at("2026-11-30T12:00:00Z")), now, BUNDLE_DEFAULT, None).stale,
        "exactly 7 days"
    );
    assert!(bundle(Some(at("2026-11-30T11:59:59Z")), now, BUNDLE_DEFAULT, None).stale);
    let failure = UpdateFailure {
        at: at("2026-12-07T11:00:00Z"),
        reason: "the bundle is signed by a key that this instance does not trust".to_owned(),
    };
    let failed = bundle(
        Some(at("2026-12-07T06:00:00Z")),
        now,
        BUNDLE_DEFAULT,
        Some(&failure),
    );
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

#[test]
fn thresholds_come_from_settings_and_refuse_a_bad_value() {
    let unset = Thresholds::read(|_| None).unwrap();
    assert_eq!(unset, Thresholds::default());
    assert_eq!(unset.kev, Duration::from_secs(48 * 3600));
    assert_eq!(unset.bundle, Duration::from_secs(168 * 3600));
    let set = Thresholds::read(|name| match name {
        "ARMOURY_STALE_AFTER_KEV" => Some("1m".to_owned()),
        "ARMOURY_BUNDLE_STALE_AFTER" => Some("72h".to_owned()),
        "ARMOURY_STALE_AFTER_END_OF_LIFE" => Some("2h".to_owned()),
        _ => None,
    })
    .unwrap();
    assert_eq!(set.limit("end_of_life", false), Duration::from_secs(7200));
    assert_eq!(set.limit("end_of_life", true), set.bundle);
    assert_eq!(set.kev, Duration::from_secs(60));
    assert_eq!(set.epss, DAILY_DEFAULT, "each feed has its own setting");
    assert_eq!(set.limit("kev", false), Duration::from_secs(60));
    assert_eq!(
        set.limit("kev", true),
        set.bundle,
        "air-gapped: the bundle's"
    );
    assert_eq!(
        set.limit("vulnerability_db", true),
        Duration::from_secs(72 * 3600)
    );
    for refused in ["0h", "48", "soon", ""] {
        let reason = Thresholds::read(|name| {
            (name == "ARMOURY_STALE_AFTER_KEV").then(|| refused.to_owned())
        })
        .unwrap_err();
        assert!(
            reason.contains("ARMOURY_STALE_AFTER_KEV"),
            "{refused}: {reason}"
        );
    }
}
