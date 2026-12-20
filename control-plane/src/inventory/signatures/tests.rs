//! Story 4.10 unit tests: the D4 classifier on cosign 3.1.6's own texts, the artifact state, the
//! signer checks and the pinned trusted root.

use std::time::Duration;

use sha2::{Digest, Sha256};

use super::{
    BUILT_IN_ROOT, BUILT_IN_ROOT_SHA256, in_scope,
    outcome::{Outcome, State, classify, combine},
    signer::{Named, Signer, helm_signers, validate},
};
use crate::tools;

const DIGEST: &str = "sha256:c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";
const KEY: &str = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEx2cjfdyIP/oq2i5nLLhhmoJFQ3wT\n0LM1PUrjrfDB2cFAxh87wlF2P313tbqZVFimwLnelG0XRZOfbBrhCxO+ww==\n-----END PUBLIC KEY-----\n";
const ISSUER: &str = "https://token.actions.githubusercontent.com";
const SUBJECT: &str = "https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1";

fn exit(code: i32, stderr: &str) -> Result<tools::Output, tools::Error> {
    Err(tools::Error::Exit {
        code: Some(code),
        stderr: stderr.to_owned(),
    })
}

fn answered(stdout: &str) -> Result<tools::Output, tools::Error> {
    Ok(tools::Output {
        stdout: stdout.as_bytes().to_vec(),
        spawn: Duration::ZERO,
        elapsed: Duration::ZERO,
    })
}

fn claim(digest: &str) -> String {
    format!(
        r#"[{{"critical":{{"identity":{{"docker-reference":"r@{digest}"}},"image":{{"docker-manifest-digest":"{digest}"}},"type":"https://sigstore.dev/cosign/sign/v1"}},"optional":{{}}}}]"#
    )
}

#[test]
fn only_a_json_answer_for_this_digest_is_verified() {
    assert_eq!(
        classify(answered(&claim(DIGEST)), DIGEST),
        Outcome::Verified
    );
    let other = "sha256:".to_owned() + &"0".repeat(64);
    for stdout in ["", "[]", "{}", "not json", &claim(&other)] {
        let outcome = classify(answered(stdout), DIGEST);
        assert!(
            matches!(outcome, Outcome::Failed(_)),
            "{stdout}: {outcome:?}"
        );
    }
}

#[test]
fn cosign_texts_give_their_outcome() {
    let untrusted = [
        (
            1,
            "Error: no matching attestations: failed to verify signature: could not verify envelope: accepted signatures do not match threshold, Found: 0, Expected 1",
        ),
        (
            12,
            "Error: no matching signatures: invalid signature when validating ASN.1 encoded signature",
        ),
        (
            1,
            "Error: no matching attestations: failed to verify signature: provided artifact digest does not match any digest in statement",
        ),
        (
            12,
            "Error: no matching signatures: invalid or missing digest in claim: sha256:abc",
        ),
        (
            1,
            "Error: no matching attestations: failed to verify certificate identity: no matching CertificateIdentity found, last error: expected SAN value \"a\", got \"b\"",
        ),
        (
            1,
            "Error: no matching attestations: expected key signature, not certificate",
        ),
        (
            1,
            "Error: no matching attestations: failed to verify log inclusion: not enough verified log entries from transparency log: 0 < 1",
        ),
        (
            12,
            "Error: no matching signatures: x509: unsupported public key type: <nil>",
        ),
    ];
    for (code, text) in untrusted {
        assert_eq!(
            classify(exit(code, text), DIGEST),
            Outcome::Untrusted,
            "{text}"
        );
    }
    let unsigned =
        "Error: no signatures found\nerror during command execution: no signatures found\n";
    assert_eq!(classify(exit(10, unsigned), DIGEST), Outcome::NotSigned);
    let failures = [
        (
            1,
            "Error: Get \"https://127.0.0.1:5000/v2/\": dial tcp 127.0.0.1:5000: connect: connection refused",
        ),
        (
            1,
            "Error: GET http://127.0.0.1:5000/v2/a/manifests/sha256-1.sig: UNAUTHORIZED: UNAUTHORIZED",
        ),
        (
            1,
            "Error: setting trusted material: getting trusted root from TUF",
        ),
        (3, "Error: a failure that no cosign version wrote before"),
        (
            1,
            "Error: no matching signatures: GET https://r/v2/: dial tcp: i/o timeout",
        ),
        (1, ""),
    ];
    for (code, text) in failures {
        let outcome = classify(exit(code, text), DIGEST);
        assert!(matches!(outcome, Outcome::Failed(_)), "{text}: {outcome:?}");
    }
    let refused = classify(
        exit(
            1,
            "Error: Get \"x\": connect: connection refused\nerror during command execution: Get \"x\": connect: connection refused\n",
        ),
        DIGEST,
    );
    assert_eq!(
        refused,
        Outcome::Failed("Get \"x\": connect: connection refused".to_owned())
    );
    let killed = classify(
        Err(tools::Error::TimedOut(Duration::from_secs(120))),
        DIGEST,
    );
    assert!(matches!(killed, Outcome::Failed(_)));
}

#[test]
fn the_artifact_state_prefers_verified_then_failed_then_untrusted() {
    let failed = Outcome::Failed("down".to_owned());
    let state = |outcomes: &[(&str, Outcome)]| {
        let named: Vec<(String, Outcome)> = outcomes
            .iter()
            .map(|(signer, outcome)| ((*signer).to_owned(), outcome.clone()))
            .collect();
        combine(&named)
    };
    assert_eq!(
        state(&[("a", failed.clone()), ("b", Outcome::Verified)]),
        (State::Verified, Some("b".to_owned()), None)
    );
    assert_eq!(
        state(&[("a", Outcome::Untrusted), ("b", failed)]),
        (State::Failed, None, Some("down".to_owned()))
    );
    assert_eq!(
        state(&[("a", Outcome::NotSigned), ("b", Outcome::Untrusted)]).0,
        State::Untrusted
    );
    assert_eq!(state(&[("a", Outcome::NotSigned)]).0, State::NotSigned);
}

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
