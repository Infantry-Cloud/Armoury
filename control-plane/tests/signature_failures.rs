//! Story 4.10 (AC 5, AC 6; D4) checks that could not run (`test-db` step, served binary, the
//! registry stub, a cosign that the test steers): a registry failure is `failed` with its reason
//! and retried, and an answer that is not a verification is never `verified`.

use std::time::Duration;

use crate::blackbox::{
    TestResult, assert_log_holds_none, becomes_true,
    bundle::Workspace,
    evidence_search::tables_holding,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        artifact_of, checks_of,
        fleet::Fleet,
        jobs::{check_jobs, run_check_jobs_now, waits_for_retry},
        key_signer,
        signer::{Form, Signer},
        watch::WatchedCosign,
    },
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};

/// The states of an artifact's ledgered checks, oldest first.
async fn states(sql: &mut PgConnection, artifact: &str) -> TestResult<Vec<Value>> {
    let entries = checks_of(sql, artifact).await?;
    Ok(entries
        .into_iter()
        .map(|entry| entry.payload["state"].clone())
        .collect())
}

#[sqlx::test(migrations = false)]
async fn a_registry_failure_is_failed_with_its_reason_and_retried(superuser: PgPool) -> TestResult {
    let work = Workspace::create("sigfailed")?;
    let cosign = WatchedCosign::create(&work)?;
    let fleet = Fleet::start(&superuser, "sigfailed", Auth::Basic, vec![cosign.env()]).await?;
    let signer = Signer::generate("failed")?;
    let image = Image::alpine("failed");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        fleet.credentials(),
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    // What cosign 3.1.6 writes when the registry refuses the connection, with the password in the
    // address as an error page can echo it.
    let authority = fleet.registry.authority();
    let password = &fleet.password;
    let refused = format!(
        "Error: Get \"https://reader:{password}@{authority}/v2/\": dial tcp {authority}: connect: connection refused\n\
         error during command execution: Get \"https://reader:{password}@{authority}/v2/\": dial tcp {authority}: connect: connection refused\n"
    );
    cosign.refuse(1, &refused)?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;

    // The failure is shown with its reason, never hidden and never "No signature found".
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "failed", 1)?;
    let reason = seen["reason"]
        .as_str()
        .ok_or("a failed check has a reason")?;
    assert!(reason.contains("connection refused"), "{seen}");
    assert!(seen["signer"].is_null(), "{seen}");
    // River retries it: the job waits after its first attempt, with a bound of 5 attempts.
    assert_eq!(waits_for_retry(&mut sql, &artifact, 1).await?, 5);
    let first = states(&mut sql, &artifact).await?;
    assert_eq!(first.last(), Some(&Value::from("failed")), "{first:?}");
    let entries = checks_of(&mut sql, &artifact).await?;
    let entry = entries.last().ok_or("no ledgered check")?;
    assert_eq!(
        entry.payload["reason"], reason,
        "the ledger holds the shown reason"
    );
    // The password is in no reason, no ledger entry, no other row and no log line.
    assert!(
        !reason.contains(password.as_str()),
        "the reason holds the password"
    );
    assert_eq!(
        tables_holding(&mut sql, &[password.as_str()]).await?,
        Vec::new()
    );
    assert_log_holds_none(&fleet.server, &[password], "a failed signature check");

    // The registry answers again: Check again runs the waiting retry now, and the reason is gone.
    cosign.allow()?;
    let checks = format!("/api/v1/artifacts/{artifact}/checks");
    let accepted = fleet.server.with_session("POST", &checks, &fleet.analyst)?;
    assert_eq!(accepted.status, 202, "{}", accepted.body);
    // NOTE: well inside the 60 s that the job's own first retry waits, so only Check again did it.
    let at_once = becomes_true(Duration::from_secs(30), || {
        Ok(fleet.server.signature(&fleet.auditor, &artifact)?["state"] == "verified")
    })?;
    assert!(at_once, "Check again did not run the waiting check");
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    assert_eq!(seen["signer"], signer.fingerprint()?.as_str(), "{seen}");
    assert!(seen["reason"].is_null(), "{seen}");
    let all = states(&mut sql, &artifact).await?;
    assert_eq!(all.last(), Some(&Value::from("verified")), "{all:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_answer_that_is_no_verification_is_never_verified(superuser: PgPool) -> TestResult {
    let work = Workspace::create("signoanswer")?;
    let cosign = WatchedCosign::create(&work)?;
    let fleet = Fleet::start(
        &superuser,
        "signoanswer",
        Auth::Anonymous,
        vec![cosign.env()],
    )
    .await?;
    let signer = Signer::generate("noanswer")?;
    let image = Image::alpine("noanswer");
    fleet.registry.image("team/app", "1", &image);
    // The image has a real signature of the trusted key, so only cosign's answer differs.
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    // D4: exit 0 without the JSON answer of a verification is not `verified`.
    cosign.refuse(0, "")?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "failed", 1)?;
    assert!(seen["signer"].is_null(), "{seen}");
    assert!(
        seen["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "{seen}"
    );
    waits_for_retry(&mut sql, &artifact, 1).await?;

    // D4: an exit and a text that the classifier does not know is `failed`, not a verdict.
    cosign.refuse(3, "Error: a failure that no cosign version wrote before\n")?;
    run_check_jobs_now(&mut sql, &artifact).await?;
    waits_for_retry(&mut sql, &artifact, 2).await?;
    let seen = fleet.server.signature(&fleet.auditor, &artifact)?;
    assert_eq!(seen["state"], "failed", "{seen}");
    let so_far = states(&mut sql, &artifact).await?;
    assert!(!so_far.is_empty(), "each failed check is in the ledger");
    assert!(!so_far.contains(&Value::from("verified")), "{so_far:?}");
    assert!(!so_far.contains(&Value::from("not_signed")), "{so_far:?}");
    let calls = cosign.verifications()?.len();
    assert!(calls >= 2, "cosign ran for each attempt: {calls}");

    // The control: the real cosign answers for the same image and policy.
    cosign.allow()?;
    run_check_jobs_now(&mut sql, &artifact).await?;
    let verified = becomes_true(Duration::from_secs(120), || {
        Ok(fleet.server.signature(&fleet.auditor, &artifact)?["state"] == "verified")
    })?;
    assert!(verified, "{}", fleet.server.log());
    Ok(())
}

/// Waits until the artifact's check jobs satisfy `done`; `what` names the awaited state.
async fn check_jobs_become(
    sql: &mut PgConnection,
    artifact: &str,
    done: fn(&[(String, i16, i16)]) -> bool,
    what: &str,
) -> TestResult {
    let mut jobs = Vec::new();
    for _ in 0..240 {
        jobs = check_jobs(sql, artifact).await?;
        if done(&jobs) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(format!("check jobs of {artifact}: no {what}: {jobs:?}").into())
}

/// Waits until no check job of the artifact is open: Check again skips a check that still runs.
async fn checks_ended(sql: &mut PgConnection, artifact: &str) -> TestResult {
    let ended = |jobs: &[(String, i16, i16)]| jobs.iter().all(|(state, _, _)| state == "completed");
    check_jobs_become(sql, artifact, ended, "end").await
}

/// Waits until a check job of the artifact waits for its retry.
async fn check_retryable(sql: &mut PgConnection, artifact: &str) -> TestResult {
    let waits = |jobs: &[(String, i16, i16)]| jobs.iter().any(|(state, _, _)| state == "retryable");
    check_jobs_become(sql, artifact, waits, "retry").await
}

/// Which read paths of the registry stub answer 500.
type Broken = fn(&str) -> bool;

/// The referrers tag of a digest (`sha256-<hex>`), but not its `.sig` tag.
fn referrers_tag(path: &str) -> bool {
    path.contains("/manifests/sha256-") && !path.ends_with(".sig")
}

fn blob(path: &str) -> bool {
    path.contains("/blobs/")
}

#[sqlx::test(migrations = false)]
async fn a_signature_read_that_the_registry_fails_is_failed_never_not_signed(
    superuser: PgPool,
) -> TestResult {
    // The real cosign: 3.1.6 says "no signatures found" when its read of the referrers or of a
    // bundle fails, so only the control plane's own read keeps that out of the result.
    let fleet = Fleet::start(&superuser, "sigbroken", Auth::Basic, Vec::new()).await?;
    let signer = Signer::generate("broken")?;
    let image = Image::alpine("broken");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        fleet.credentials(),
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
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    checks_ended(&mut sql, &artifact).await?;
    let checks = format!("/api/v1/artifacts/{artifact}/checks");

    let faults: [(Broken, &str); 2] = [
        (referrers_tag, "did not answer the read of its signatures"),
        (blob, "lists a signature bundle"),
    ];
    for (broken, words) in faults {
        fleet.registry.break_reads(broken);
        let accepted = fleet.server.with_session("POST", &checks, &fleet.analyst)?;
        assert_eq!(accepted.status, 202, "{}", accepted.body);
        let seen = fleet
            .server
            .signature_becomes(&fleet.auditor, &artifact, "failed")?;
        let reason = seen["reason"]
            .as_str()
            .ok_or("a failed check has a reason")?;
        assert!(reason.contains(words), "{seen}");
        assert!(!reason.contains(fleet.password.as_str()), "{seen}");
        // Check again skips a check that still runs, so the failed one must wait for its retry.
        check_retryable(&mut sql, &artifact).await?;

        // The registry answers again: the same check verifies the signature.
        fleet.registry.recover();
        let accepted = fleet.server.with_session("POST", &checks, &fleet.analyst)?;
        assert_eq!(accepted.status, 202, "{}", accepted.body);
        fleet
            .server
            .signature_becomes(&fleet.auditor, &artifact, "verified")?;
        checks_ended(&mut sql, &artifact).await?;
    }
    let all = states(&mut sql, &artifact).await?;
    assert!(!all.contains(&Value::from("not_signed")), "{all:?}");
    assert_eq!(all.last(), Some(&Value::from("verified")), "{all:?}");
    Ok(())
}
