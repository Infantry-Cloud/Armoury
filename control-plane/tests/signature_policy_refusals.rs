//! Story 4.10 (AC 2; D1) signers that the policy refuses (`test-db` step, served binary): a key
//! that is not an ECDSA P-256 public key, an identity without an issuer or a subject, and a
//! duplicate are each a 400 that stores nothing.

use serde_json::json;
use sqlx::{PgPool, query_scalar};

use crate::blackbox::{
    TestResult, assert_log_holds_none,
    evidence_search::tables_holding,
    registry_stub::Auth,
    signatures::{fleet::Fleet, key_signer, keyless_signer, policy_changes, signer::Signer},
};

const ISSUER: &str = "https://token.actions.githubusercontent.com";
const SUBJECT: &str = "https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1";
/// Public keys that are not ECDSA P-256: Ed25519 and P-384.
const ED25519: &str = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAUb9bue/XQnfd34w/MhdMjVo8soKZZ/6dueTWI2cHP2A=\n-----END PUBLIC KEY-----\n";
const P384: &str = "-----BEGIN PUBLIC KEY-----\nMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAE2PGfvPnQJ9shvOYtIkdfYCiG36F5eBkV\nhFruM8+E/UZI9VjHVET56QcwauHBxVcke/rbJoCgZBPad0O/kDaeA5asrgaFJOgf\nqmRE4xjWY/B60r6maepFaMs/PaHif1xN\n-----END PUBLIC KEY-----\n";

#[sqlx::test(migrations = false)]
async fn a_bad_signer_is_refused(superuser: PgPool) -> TestResult {
    let fleet = Fleet::start(&superuser, "sigbadsigner", Auth::Anonymous, Vec::new()).await?;
    let signer = Signer::generate("bad-signer")?;
    let (key, keyless) = (
        key_signer(&signer.public_pem()?),
        keyless_signer(ISSUER, SUBJECT),
    );
    let private = signer.private_pem()?;
    let refused = [
        ("text that is no PEM", vec![key_signer("not a key")]),
        ("an Ed25519 key", vec![key_signer(ED25519)]),
        ("a P-384 key", vec![key_signer(P384)]),
        ("a private key", vec![key_signer(&private)]),
        ("a key signer without a key", vec![json!({ "kind": "key" })]),
        ("an empty issuer", vec![keyless_signer("", SUBJECT)]),
        ("an empty subject", vec![keyless_signer(ISSUER, " ")]),
        (
            "no subject",
            vec![json!({ "kind": "keyless", "issuer": ISSUER })],
        ),
        (
            "an unknown kind",
            vec![json!({ "kind": "x509", "issuer": ISSUER, "subject": SUBJECT })],
        ),
        ("the same key twice", vec![key.clone(), key.clone()]),
        (
            "the same identity twice",
            vec![keyless.clone(), keyless.clone()],
        ),
        (
            "a bad signer beside a good one",
            vec![key.clone(), key_signer(ED25519)],
        ),
    ];
    for (what, signers) in &refused {
        let response = fleet.server.put_policy(&fleet.admin, 0, signers)?;
        assert_eq!(response.status, 400, "{what}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request", "{what}");
    }
    // Nothing was stored: no version, no ledger entry, and no line of the private key anywhere.
    let mut sql = fleet.store.sql().await?;
    assert_eq!(fleet.server.policy(&fleet.admin)?["version"], 0);
    let stored: i64 = query_scalar("SELECT count(*) FROM inventory.signature_policies")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(stored, 0);
    assert_eq!(policy_changes(&mut sql).await?.len(), 0);
    let key_lines: Vec<&str> = private
        .lines()
        .filter(|line| line.len() > 40 && !line.starts_with("-----"))
        .collect();
    assert!(!key_lines.is_empty(), "the private key has body lines");
    assert_eq!(tables_holding(&mut sql, &key_lines).await?, Vec::new());
    assert_log_holds_none(&fleet.server, &key_lines, "a refused signer");

    // The control: the same request with the good signers is a new version.
    let accepted = fleet.server.put_policy(&fleet.admin, 0, &[key, keyless])?;
    assert_eq!(accepted.status, 200, "{}", accepted.body);
    assert_eq!(accepted.json()?["version"], 1, "{}", accepted.body);
    Ok(())
}
