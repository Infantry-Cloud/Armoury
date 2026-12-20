//! Story 4.10 unit tests: the signer checks, the Helm list, the scope rule and the pinned trusted
//! root. The D4 classifier has its tests in `outcome/tests.rs`.

use sha2::{Digest, Sha256};

use super::{
    BUILT_IN_ROOT, BUILT_IN_ROOT_SHA256, in_scope,
    signer::{IDENTITY_LIMIT, Named, SIGNER_LIMIT, Signer, helm_signers, validate},
};

const KEY: &str = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEx2cjfdyIP/oq2i5nLLhhmoJFQ3wT\n0LM1PUrjrfDB2cFAxh87wlF2P313tbqZVFimwLnelG0XRZOfbBrhCxO+ww==\n-----END PUBLIC KEY-----\n";
const ISSUER: &str = "https://token.actions.githubusercontent.com";
const SUBJECT: &str = "https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1";

fn named<'a>(
    kind: &'a str,
    key: Option<&'a str>,
    issuer: Option<&'a str>,
    subject: Option<&'a str>,
) -> Named<'a> {
    Named {
        kind,
        public_key: key,
        issuer,
        subject,
    }
}

#[test]
fn signers_are_checked_and_named() {
    let signers = validate([
        named("key", Some(KEY), None, None),
        named("keyless", None, Some(ISSUER), Some(&format!(" {SUBJECT} "))),
    ])
    .expect("two good signers");
    let Signer::Key { fingerprint, .. } = &signers[0] else {
        panic!("a key signer: {signers:?}");
    };
    assert!(fingerprint.starts_with("sha256:") && fingerprint.len() == 71);
    assert_eq!(signers[0].label(), *fingerprint);
    assert_eq!(signers[1].label(), format!("{SUBJECT} ({ISSUER})"));
    let refused = [
        vec![named("key", None, None, None)],
        vec![named("key", Some("not a key"), None, None)],
        vec![named("keyless", None, Some(""), Some(SUBJECT))],
        vec![named("keyless", None, Some(ISSUER), None)],
        vec![named("x509", None, Some(ISSUER), Some(SUBJECT))],
        vec![
            named("key", Some(KEY), None, None),
            named("key", Some(KEY), None, None),
        ],
    ];
    for signers in refused {
        assert!(validate(signers).is_err());
    }
}

fn keyless(subject: &str) -> Named<'_> {
    named("keyless", None, Some(ISSUER), Some(subject))
}

#[test]
fn a_signer_list_and_an_identity_have_a_bound() {
    let subjects: Vec<String> = (0..=SIGNER_LIMIT)
        .map(|n| format!("{SUBJECT}/{n}"))
        .collect();
    let at_limit = subjects.iter().take(SIGNER_LIMIT).map(|s| keyless(s));
    assert_eq!(validate(at_limit).map(|kept| kept.len()), Ok(SIGNER_LIMIT));
    let reason = validate(subjects.iter().map(|s| keyless(s))).expect_err("101 signers");
    assert!(reason.contains("at most 100"), "{reason}");

    let longest = "s".repeat(IDENTITY_LIMIT);
    assert!(validate([keyless(&longest)]).is_ok());
    for bad in [
        format!("{longest}s"),
        format!("{SUBJECT}\n--key"),
        "a\u{0}b".to_owned(),
    ] {
        let as_subject = validate([keyless(&bad)]).expect_err("a bad subject");
        assert!(
            as_subject.contains("signer 1 has a subject"),
            "{as_subject}"
        );
        let as_issuer = validate([named("keyless", None, Some(&bad), Some(SUBJECT))]);
        assert!(as_issuer.is_err(), "{bad:?} as an issuer");
    }
    // The same identity with spaces around it is the same signer.
    let spaced = format!(" {SUBJECT} ");
    let twice = validate([keyless(SUBJECT), keyless(&spaced)]).expect_err("a duplicate");
    assert!(twice.contains("signer 2 is in the list twice"), "{twice}");
}

#[test]
fn the_helm_list_uses_the_helm_key_names() {
    let text = format!(
        r#"[{{"kind":"key","publicKey":{}}},{{"kind":"keyless","issuer":"{ISSUER}","subject":"{SUBJECT}"}}]"#,
        serde_json::to_string(KEY).expect("a JSON string")
    );
    assert_eq!(helm_signers(&text).expect("the Helm list").len(), 2);
    assert_eq!(helm_signers("").expect("no list"), Vec::new());
    assert_eq!(helm_signers("[]").expect("no list"), Vec::new());
    assert!(helm_signers(r#"[{"kind":"key","public_key":"x"}]"#).is_err());
    assert!(helm_signers("{").is_err());
}

#[test]
fn signature_manifests_and_packages_are_out_of_scope() {
    assert!(in_scope("image", None));
    assert!(in_scope(
        "oci_artifact",
        Some("application/vnd.cncf.helm.config.v1+json")
    ));
    for kind in [
        "application/vnd.dev.sigstore.bundle.v0.3+json",
        "application/vnd.dev.cosign.simplesigning.v1+json",
        "application/vnd.dsse.envelope.v1+json",
        "application/vnd.in-toto+json",
    ] {
        assert!(!in_scope("oci_artifact", Some(kind)), "{kind}");
    }
    assert!(!in_scope("package", None));
    assert!(!in_scope("filesystem", None));
}

#[test]
fn the_built_in_trusted_root_is_the_pinned_file() {
    assert_eq!(
        hex::encode(Sha256::digest(BUILT_IN_ROOT.as_bytes())),
        BUILT_IN_ROOT_SHA256
    );
}
