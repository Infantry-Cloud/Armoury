//! Story 4.10 (D4) unit tests: the classifier on cosign 3.1.6's own texts, a verdict after the
//! proxy guard and the registry's own answer, and the artifact state.

use std::time::Duration;

use super::{FAULTS, Outcome, State, classify, combine, confirmed, guarded};
use crate::tools;

const DIGEST: &str = "sha256:c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";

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
    // Every claim names the digest: one claim for it beside one for another digest is no answer.
    let (ours, theirs) = (claim(DIGEST), claim(&other));
    let mixed = format!(
        "{},{}",
        ours.trim_end_matches(']'),
        theirs.trim_start_matches('[')
    );
    for stdout in ["", "[]", "{}", "not json", &theirs, &mixed] {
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
    // A cosign that a signal stopped gave no verdict, whatever it wrote before.
    let stopped = classify(
        Err(tools::Error::Exit {
            code: None,
            stderr: unsigned.to_owned(),
        }),
        DIGEST,
    );
    assert!(matches!(stopped, Outcome::Failed(_)), "{stopped:?}");
}

#[test]
fn a_registry_fault_inside_a_verdict_text_is_failed() {
    // What go-containerregistry and Go's HTTP client write for a registry or network fault.
    let faults = [
        "dial tcp 10.0.0.1:443: connect: network is unreachable",
        "connect: connection refused",
        "read tcp 10.0.0.1:443: read: connection reset by peer",
        "write tcp 10.0.0.1:443: write: broken pipe",
        "lookup r.example: no such host",
        "lookup r.example on 10.0.0.2:53: server misbehaving",
        "proxyconnect tcp: the tunnel was refused",
        "GET https://r/v2/a/blobs/sha256:1: UNAUTHORIZED: authentication required",
        "GET https://r/v2/a/blobs/sha256:1: DENIED: denied",
        "GET https://r/v2/a/blobs/sha256:1: TOOMANYREQUESTS: slow down",
        "GET https://r/v2/a/blobs/sha256:1: UNKNOWN: unknown",
        "GET https://r/v2/a/blobs/sha256:1: unexpected status code 503 Service Unavailable",
        "remote error: tls: internal error",
        "net/http: TLS handshake timeout",
        "net/http: request canceled (Client.Timeout exceeded while awaiting headers)",
        "context deadline exceeded",
        "Get \"https://r/v2/a/blobs/sha256:1\": EOF",
        "read tcp 10.0.0.1:443: i/o timeout",
    ];
    // Each text holds one entry of the list only, so no entry hides behind another.
    assert_eq!(faults.len(), FAULTS.len());
    for entry in FAULTS {
        let holding = faults.iter().filter(|text| text.contains(entry)).count();
        assert_eq!(holding, 1, "{entry}");
    }
    for fault in faults {
        for verdict in ["no matching signatures", "no signatures found"] {
            let text = format!(
                "Error: {verdict}: {fault}\nerror during command execution: {verdict}: {fault}\n"
            );
            let outcome = classify(exit(1, &text), DIGEST);
            assert!(matches!(outcome, Outcome::Failed(_)), "{text}: {outcome:?}");
        }
    }
    // A certificate that no trusted authority signed is a verdict, not a fault.
    let unknown_authority =
        "Error: no matching signatures: x509: certificate signed by unknown authority";
    assert_eq!(
        classify(exit(12, unknown_authority), DIGEST),
        Outcome::Untrusted
    );
}

#[test]
fn a_verdict_stands_only_with_a_clean_guard_and_the_registrys_own_answer() {
    // The proxy guard refused or did not reach a host: cosign's verdict is not trusted (DW-185).
    for verdict in [Outcome::NotSigned, Outcome::Untrusted] {
        let outcome = guarded(verdict, Some("blobs.example".to_owned()));
        let Outcome::Failed(reason) = outcome else {
            panic!("a verdict after a guard failure: {outcome:?}");
        };
        assert!(reason.contains("blobs.example"), "{reason}");
    }
    let kept = [Outcome::Verified, Outcome::NotSigned, Outcome::Untrusted];
    for outcome in kept {
        assert_eq!(guarded(outcome.clone(), None), outcome);
    }
    assert_eq!(
        guarded(Outcome::Verified, Some("x".to_owned())),
        Outcome::Verified
    );

    // "No signatures found" stands only when the registry itself lists no signature bundle.
    assert_eq!(confirmed(Ok(false)), Outcome::NotSigned);
    let unread = confirmed(Ok(true));
    assert!(
        matches!(&unread, Outcome::Failed(reason) if reason.contains("could not read")),
        "{unread:?}"
    );
    let down = confirmed(Err("500 Internal Server Error".to_owned()));
    assert!(
        matches!(&down, Outcome::Failed(reason) if reason.contains("500 Internal")),
        "{down:?}"
    );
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
