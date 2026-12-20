//! Story 4.10 (AC 5; D4) a check that cannot start (`test-db` step, served binary, the registry
//! stub, a cosign that reports no version at the start): it is `failed` with its reason, ledgered
//! and retried, never "Not checked yet" for ever.

use crate::blackbox::{
    TestResult,
    bundle::Workspace,
    posture::timestamp,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        artifact_of, assert_checked, checks_of,
        fleet::Fleet,
        jobs::{run_check_jobs_now, waits_for_retry},
        key_signer,
        signer::{Form, Signer},
        watch::WatchedCosign,
    },
};
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn a_check_without_a_cosign_version_is_failed_and_retried(superuser: PgPool) -> TestResult {
    let work = Workspace::create("signoversion")?;
    let cosign = WatchedCosign::create(&work)?;
    cosign.without_version(true)?;
    let mut fleet = Fleet::start(
        &superuser,
        "signoversion",
        Auth::Anonymous,
        vec![cosign.env()],
    )
    .await?;
    let signer = Signer::generate("noversion")?;
    let image = Image::alpine("noversion");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;

    // The check stops before any `verify`, and says why: a signed image is never shown as unsigned.
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "failed", 1)?;
    let reason = seen["reason"]
        .as_str()
        .ok_or("a failed check has a reason")?;
    assert!(reason.contains("did not report its version"), "{seen}");
    assert_eq!(seen["cosign_version"], "unknown", "{seen}");
    assert!(seen["signer"].is_null(), "{seen}");
    let failed_at = timestamp(&seen["checked_at"])?;
    assert_eq!(
        cosign.verifications()?.len(),
        0,
        "verify ran without a version"
    );
    assert!(
        !cosign.calls("version")?.is_empty(),
        "the start asked cosign"
    );

    // The result is in the ledger with the unknown version, and River retries it (5 attempts).
    let entries = checks_of(&mut sql, &artifact).await?;
    let entry = entries.last().ok_or("no ledgered check")?;
    assert_eq!(entry.payload["state"], "failed", "{entry:?}");
    assert_eq!(entry.payload["reason"], reason, "{entry:?}");
    assert_eq!(entry.tool_versions["cosign"], "unknown", "{entry:?}");
    assert_eq!(waits_for_retry(&mut sql, &artifact, 1).await?, 5);

    // The control: a start whose cosign answers verifies the same image under the same policy.
    cosign.without_version(false)?;
    let restarted = jiff::Timestamp::now();
    fleet.restart(Vec::new())?;
    run_check_jobs_now(&mut sql, &artifact).await?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    // The new row replaces each field of the failed one: the real version, no reason, a later time.
    let fingerprint = signer.fingerprint()?;
    assert_checked(&seen, "verified", Some(&fingerprint), 1, restarted)?;
    assert!(seen["reason"].is_null(), "{seen}");
    assert!(timestamp(&seen["checked_at"])? > failed_at, "{seen}");
    Ok(())
}
