//! Story 4.10 (AC 7, AC 3; D2) the signature result in `GET /api/v1/artifacts/{id}` (`test-db` step,
//! served binary, the registry stub, a watched real cosign): `pending` until the check for the
//! current policy version ends, then every field of the result; and Check again checks it again.

use std::time::Duration;

use crate::blackbox::{
    TestResult, becomes_true,
    bundle::Workspace,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        artifact_of, assert_checked, checks_of,
        fleet::Fleet,
        jobs::jobs_finalised,
        key_signer,
        signer::{Form, Signer},
        watch::WatchedCosign,
    },
};
use jiff::Timestamp;
use serde_json::Value;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn the_detail_carries_the_signature_result(superuser: PgPool) -> TestResult {
    let started = Timestamp::now();
    let work = Workspace::create("sigdetail")?;
    let cosign = WatchedCosign::create(&work)?;
    let fleet = Fleet::start(&superuser, "sigdetail", Auth::Anonymous, vec![cosign.env()]).await?;
    let (signer, other) = (
        Signer::generate("detail")?,
        Signer::generate("detail-other")?,
    );
    let image = Image::alpine("detail");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    // AC 7: `signature` is always there. Without a policy it has the state only.
    let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
    assert_eq!(seen["state"], "no_policy", "{seen}");
    assert!(
        seen["signer"].is_null() && seen["checked_at"].is_null(),
        "{seen}"
    );

    // While the check for the current policy version runs, the result is `pending`.
    cosign.hold(true)?;
    let key = key_signer(&signer.public_pem()?);
    fleet
        .server
        .set_policy(&fleet.admin, std::slice::from_ref(&key))?;
    let running = |calls: usize| {
        becomes_true(Duration::from_secs(120), || {
            Ok(cosign.verifications()?.len() >= calls)
        })
    };
    assert!(
        running(1)?,
        "no cosign verify call:\n{}",
        fleet.server.log()
    );
    let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
    assert_eq!(seen["state"], "pending", "{seen}");
    assert!(
        seen["signer"].is_null() && seen["policy_version"].is_null(),
        "{seen}"
    );
    cosign.hold(false)?;
    let fingerprint = signer.fingerprint()?;
    // Every role reads the result: state, signer, policy version, cosign version and check time.
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    for session in [&fleet.auditor, &fleet.analyst, &fleet.admin] {
        let seen = fleet.server.signature(session, &artifact)?;
        assert_checked(&seen, "verified", Some(&fingerprint), 1, started)?;
        assert!(seen["reason"].is_null(), "{seen}");
    }

    // A result of an older policy version is not shown as the current one.
    cosign.hold(true)?;
    let calls = cosign.verifications()?.len();
    fleet
        .server
        .set_policy(&fleet.admin, &[key, key_signer(&other.public_pem()?)])?;
    assert!(
        running(calls + 1)?,
        "no check after the change:\n{}",
        fleet.server.log()
    );
    let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
    assert_eq!(seen["state"], "pending", "{seen}");
    assert!(
        seen["signer"].is_null() && seen["policy_version"].is_null(),
        "{seen}"
    );
    cosign.hold(false)?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 2)?;
    assert_checked(&seen, "verified", Some(&fingerprint), 2, started)?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn check_again_checks_the_signature_again(superuser: PgPool) -> TestResult {
    let fleet = Fleet::start(&superuser, "sigcheckagain", Auth::Basic, Vec::new()).await?;
    let signer = Signer::generate("checkagain")?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    let image = Image::alpine("later");
    fleet.registry.image("team/app", "1", &image);
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "not_signed", 1)?;

    // Signed after its discovery: the result stays until Check again (DW-184).
    signer.sign(
        &fleet.registry,
        fleet.credentials(),
        "team/app",
        &image.digest,
        Form::Legacy,
    )?;
    jobs_finalised(&mut sql, &artifact).await?;
    let checks = format!("/api/v1/artifacts/{artifact}/checks");
    let accepted = fleet.server.with_session("POST", &checks, &fleet.analyst)?;
    assert_eq!(accepted.status, 202, "{}", accepted.body);
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    assert_eq!(seen["signer"], signer.fingerprint()?.as_str(), "{seen}");
    let states: Vec<Value> = checks_of(&mut sql, &artifact)
        .await?
        .into_iter()
        .map(|entry| entry.payload["state"].clone())
        .collect();
    assert_eq!(states, ["not_signed", "verified"]);
    Ok(())
}
