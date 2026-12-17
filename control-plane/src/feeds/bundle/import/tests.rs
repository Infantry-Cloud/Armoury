//! The import's rules without a database: the key by its hint, the not-newer order and the CVE List base.

use super::{
    plan::{Change, cve_change, order},
    trust::{CHART_VALUE, SETTING, TrustedKeys, UNTRUSTED},
};
use crate::feeds::bundle::manifest::Component;

/// A P-256 public key that cosign 3.1.6 wrote (also in `signing/key/tests.rs`).
const PUBLIC: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEl2yGPXdE9Bt9dFeEp2qTcZMk8IXX
t7YhOo8Proopqk7ebi0dkaWXYDXDY/LNXrR67Y3D+BU0kQLRoc0FdNDGEw==
-----END PUBLIC KEY-----
";

#[test]
fn the_key_is_chosen_by_the_signature_hint() {
    let keys = TrustedKeys::parse(PUBLIC).unwrap();
    // base64 of the key's DER SHA-256 (c62bdd01…), as cosign writes the hint.
    let hint = "xivdAZXmVJakKFPKHw5BWn6SBNku7/Z6KL/74P9adxA=";
    assert_eq!(keys.by_hint(hint).unwrap().pem, PUBLIC);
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
