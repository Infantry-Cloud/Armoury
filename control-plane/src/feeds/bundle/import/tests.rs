//! The import's rules without a database: the key by its hint, the not-newer rule, the CVE List chain,
//! the document versions, the stale marks and a stopped upload.

use super::{
    Imported, Mark, Refusal,
    activate::same_version,
    cve_list::documents,
    failure_of,
    plan::{Change, cve_change, document_change, goes_forward, order, refused, restored},
    trust::{CHART_VALUE, SETTING, TrustedKeys, UNTRUSTED},
};
use crate::feeds::bundle::manifest::{Component, File};

/// A P-256 public key that cosign 3.1.6 wrote (also in `signing/key/tests.rs`).
const PUBLIC: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEl2yGPXdE9Bt9dFeEp2qTcZMk8IXX
t7YhOo8Proopqk7ebi0dkaWXYDXDY/LNXrR67Y3D+BU0kQLRoc0FdNDGEw==
-----END PUBLIC KEY-----
";
/// Another P-256 public key (made with openssl for this test), trusted before `PUBLIC`.
const OTHER: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEtVMUijLaobe6se9OqQcZHJFP/4O0
KrOBkun6nMJzB8u5p+Uzg5H2qx9KszeDqKF3nXcFWEiEf1HOjNrCfPQ8pA==
-----END PUBLIC KEY-----
";

#[test]
fn the_key_is_chosen_by_the_signature_hint() {
    let keys = TrustedKeys::parse(&format!("{OTHER}{PUBLIC}")).unwrap();
    assert_eq!(keys.len(), 2);
    // base64 of the key's DER SHA-256 (c62bdd01…), as cosign writes the hint.
    let hint = "xivdAZXmVJakKFPKHw5BWn6SBNku7/Z6KL/74P9adxA=";
    assert_eq!(keys.by_hint(hint).unwrap().pem, PUBLIC);
    let other_hint = "b3QvnhheP2t1Sq9fO4ivbuiiOSYlj72M+Xqjqs39oiY=";
    assert_eq!(keys.by_hint(other_hint).unwrap().pem, OTHER);
    let other = keys.by_hint("AAAA").unwrap_err();
    assert!(
        other.contains(UNTRUSTED) && other.contains(CHART_VALUE),
        "{other}"
    );
    assert!(keys.any().is_ok());
}

#[test]
fn no_key_refuses_every_import_and_a_bad_block_names_the_setting() {
    let none = TrustedKeys::parse("").unwrap();
    assert_eq!(none.len(), 0);
    assert!(none.any().unwrap_err().contains(CHART_VALUE));
    let bad = TrustedKeys::parse("not a public key").unwrap_err();
    assert!(bad.starts_with(SETTING), "{bad}");
}

#[test]
fn a_component_is_newer_only_past_the_active_one() {
    assert_eq!(order(2, None), Change::Newer);
    assert_eq!(order(2, Some(1)), Change::Newer);
    assert_eq!(order(2, Some(2)), Change::Equal);
    assert_eq!(order(1, Some(2)), Change::Older);
}

#[test]
fn a_kev_or_epss_document_is_older_only_when_published_before_the_active_one() {
    let active = ("sha256:a", 100);
    assert_eq!(
        document_change((Some("sha256:a"), 50), active),
        Change::Equal
    );
    assert_eq!(
        document_change((Some("sha256:b"), 50), active),
        Change::Older
    );
    assert_eq!(
        document_change((Some("sha256:b"), 100), active),
        Change::Newer
    );
    assert_eq!(
        document_change((Some("sha256:b"), 150), active),
        Change::Newer
    );
}

#[test]
fn an_osv_record_never_goes_back() {
    assert!(goes_forward(2, None));
    assert!(goes_forward(2, Some(&1)));
    assert!(!goes_forward(2, Some(&2)));
    assert!(!goes_forward(1, Some(&2)));
}

#[test]
fn without_a_db_folder_only_the_newest_recorded_db_comes_back() {
    let at = |text: &str| text.parse::<jiff::Timestamp>().unwrap();
    let newest = Some(at("2026-12-16T00:00:00Z"));
    assert_eq!(restored(at("2026-12-16T00:00:00Z"), newest), Change::Newer);
    assert_eq!(restored(at("2026-12-17T00:00:00Z"), newest), Change::Newer);
    assert_eq!(restored(at("2026-12-15T00:00:00Z"), newest), Change::Older);
    assert_eq!(restored(at("2026-12-15T00:00:00Z"), None), Change::Newer);
}

fn cve(kind: &str, base: Option<&str>, version: &str) -> Component {
    Component {
        name: "cve_list".to_owned(),
        source: "https://example.test/".to_owned(),
        version: version.to_owned(),
        published: "2026-12-17T00:00:00Z".to_owned(),
        retrieved_at: "2026-12-17T00:00:00Z".to_owned(),
        kind: Some(kind.to_owned()),
        base: base.map(str::to_owned),
        mode: None,
        files: Vec::new(),
    }
}

#[test]
fn a_cve_list_delta_must_start_at_the_active_version() {
    let active = Some("2026-12-16".parse().unwrap());
    let on_active = cve("delta", Some("2026-12-16"), "2026-12-17");
    assert_eq!(cve_change(&on_active, active), Ok(Change::Newer));
    let other = cve_change(&cve("delta", Some("2026-12-15"), "2026-12-17"), active).unwrap_err();
    assert!(
        other.contains("2026-12-15") && other.contains("2026-12-16"),
        "{other}"
    );
    assert!(cve_change(&on_active, None).is_err(), "no active version");
    // An older or equal delta is not newer, whatever its base.
    let old = cve("delta", Some("2026-12-10"), "2026-12-16");
    assert_eq!(cve_change(&old, active), Ok(Change::Equal));
    assert_eq!(
        cve_change(&cve("baseline", None, "2026-12-15"), active),
        Ok(Change::Older)
    );
    assert_eq!(
        cve_change(&cve("baseline", None, "2026-12-17"), None),
        Ok(Change::Newer)
    );
}

#[test]
fn a_bundle_is_refused_when_any_component_is_older_or_none_is_newer() {
    use Change::{Equal, Newer, Older};
    assert!(!refused(&[Newer, Equal, Equal, Equal, Equal, Equal]));
    assert!(!refused(&[Equal, Equal, Equal, Equal, Newer, Equal]));
    assert!(
        !refused(&[Equal, Equal, Equal, Equal, Equal, Newer]),
        "only the end-of-life data is newer"
    );
    assert!(refused(&[Equal; 6]), "none newer");
    assert!(
        refused(&[Newer, Older, Equal, Equal, Equal, Equal]),
        "an older KEV"
    );
    assert!(
        refused(&[Newer, Newer, Newer, Newer, Newer, Older]),
        "any older"
    );
}

#[test]
fn a_rejection_or_failure_marks_the_feeds_stale_but_a_not_newer_refusal_does_not() {
    let imported = Ok(Imported {
        manifest_digest: "sha256:a".to_owned(),
        created_at: "2026-12-17T00:00:00Z".to_owned(),
        components: Vec::new(),
    });
    assert_eq!(failure_of(&imported), Mark::Clear);
    let rejected = Err(Refusal::Rejected("bad".to_owned()));
    assert_eq!(failure_of(&rejected), Mark::Stale("bad"));
    let failed = Err(Refusal::Failed("no disk".to_owned()));
    assert_eq!(failure_of(&failed), Mark::Stale("no disk"));
    let not_newer = Err(Refusal::NotNewer {
        older: vec!["kev".to_owned()],
        unchanged: Vec::new(),
    });
    assert_eq!(failure_of(&not_newer), Mark::Keep);
}

#[test]
fn a_document_of_another_version_than_the_manifest_is_rejected() {
    let mut kev = cve("baseline", None, "2026.12.16");
    kev.name = "kev".to_owned();
    assert_eq!(same_version(&kev, "2026.12.16"), Ok(()));
    let Err(Refusal::Rejected(reason)) = same_version(&kev, "2026.12.15") else {
        panic!("another version is rejected");
    };
    assert_eq!(
        reason,
        "kev: its document is version 2026.12.15, not the manifest's 2026.12.16"
    );
}

/// A delta file of the CVE List component, only named: the checks below refuse it before it is read.
fn delta_file(day: &str) -> File {
    File {
        path: format!("components/cve_list/{day}_delta_CVEs_at_end_of_day.zip"),
        size: 1,
        checksum: format!("sha256:{}", "0".repeat(64)),
    }
}

#[tokio::test]
async fn cve_list_deltas_must_follow_their_base_day_by_day_to_the_manifest_version() {
    let extracted = std::env::temp_dir();
    let rejection = |result: Result<_, Refusal>| match result {
        Err(Refusal::Rejected(reason)) => reason,
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("the deltas were accepted"),
    };
    // The first delta must be the base day's.
    let mut skipped = cve("delta", Some("2026-12-15"), "2026-12-16");
    skipped.files = vec![delta_file("2026-12-14")];
    let reason = rejection(documents(&skipped, &extracted).await);
    assert!(
        reason.contains("2026-12-14_delta_CVEs_at_end_of_day.zip is not the delta of 2026-12-15"),
        "{reason}"
    );
    // Deltas that end before the manifest's version.
    let short = cve("delta", Some("2026-12-15"), "2026-12-16");
    let reason = rejection(documents(&short, &extracted).await);
    assert_eq!(
        reason,
        "cve_list: its deltas end at 2026-12-15, not 2026-12-16"
    );
}

#[tokio::test]
async fn an_upload_that_stops_sending_is_cut() {
    let folder =
        crate::tools::RunFolder::create(&std::env::temp_dir(), "armoury-test-idle-").unwrap();
    let stalled = futures::stream::pending::<Result<axum::body::Bytes, std::io::Error>>();
    let body = axum::body::Body::from_stream(stalled);
    let idle = std::time::Duration::from_millis(50);
    let received = super::api::receive(body, &folder.path().join("bundle.tar"), idle).await;
    assert!(
        matches!(received, Err(super::api::Received::Cut(_))),
        "{received:?}"
    );
}
