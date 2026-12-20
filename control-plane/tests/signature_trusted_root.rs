//! Story 4.10 (AC 4; O8) the Sigstore trusted root (`test-db` step, served binary, the registry
//! stub, the real cosign): the root from the setting replaces the built-in one, so a keyless
//! signature verifies only when that root trusts its certificate authority and log.

use serde_json::Value;
use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    registry_stub::Auth,
    signatures::{
        TRUSTED_ROOT, artifact_of, checks_of,
        fleet::Fleet,
        jobs::jobs_finalised,
        keyless::{self, Podinfo},
        keyless_signer,
    },
};

/// A Sigstore trusted root that trusts no certificate authority and no log.
const EMPTY_ROOT: &str = r#"{"mediaType":"application/vnd.dev.sigstore.trustedroot+json;version=0.1","tlogs":[],"certificateAuthorities":[],"ctlogs":[],"timestampAuthorities":[]}"#;

#[sqlx::test(migrations = false)]
async fn a_replaced_trusted_root_is_the_only_trust_anchor(superuser: PgPool) -> TestResult {
    // O8: `control-plane.signatures.trustedRoot` replaces the built-in root. This one trusts nobody.
    let env = vec![(TRUSTED_ROOT, Some(EMPTY_ROOT.to_owned()))];
    let mut fleet = Fleet::start(&superuser, "sigroot", Auth::Anonymous, env).await?;
    let podinfo = Podinfo::load()?;
    podinfo.serve(&fleet.registry);
    fleet.server.set_policy(
        &fleet.admin,
        &[keyless_signer(keyless::ISSUER, keyless::SUBJECT)],
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &podinfo.image.digest).await?;
    // The right issuer and subject, but no trusted authority issued the certificate.
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "untrusted", 1)?;
    assert!(seen["signer"].is_null(), "{seen}");

    // The control: with the built-in root, the same policy and signature verify at Check again.
    // The job ends first, so the restart leaves no `running` job that Check again would skip.
    jobs_finalised(&mut sql, &artifact).await?;
    fleet.restart(vec![(TRUSTED_ROOT, None)])?;
    let checks = format!("/api/v1/artifacts/{artifact}/checks");
    let accepted = fleet.server.with_session("POST", &checks, &fleet.analyst)?;
    assert_eq!(accepted.status, 202, "{}", accepted.body);
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    let states: Vec<Value> = checks_of(&mut sql, &artifact)
        .await?
        .into_iter()
        .map(|entry| entry.payload["state"].clone())
        .collect();
    assert_eq!(states, ["untrusted", "verified"]);
    Ok(())
}
