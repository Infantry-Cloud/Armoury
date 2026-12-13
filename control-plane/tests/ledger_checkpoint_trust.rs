//! Story 4.11 trust tests (`test-db` step; AC 5): verification trusts only the mounted key and the
//! chart's previous public keys, never a key because the ledger holds it, and it never reports
//! `intact` when it cannot read the checkpoints outside the database.

use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    checkpoints::{
        KEY_ADDED, OUTSIDE, UNTRUSTED_KEY, VERIFICATION, entries_of, key::SigningKey,
        signer::Signer,
    },
};

#[sqlx::test(migrations = false)]
async fn a_previous_key_from_the_chart_keeps_old_checkpoints_verifiable(
    superuser: PgPool,
) -> TestResult {
    let signer = Signer::start(&superuser, "rotation", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(1, 2).await?;

    // The Secret gets a new key and `previousPublicKeys` the old public key.
    let next = SigningKey::generated(&signer.work, "next")?;
    let (signer, old) = signer.rotated(next, true)?;
    let report = signer.verification()?;
    assert_eq!(
        report["status"], "intact",
        "the old checkpoints verify: {report}"
    );
    assert_eq!(
        report["latest_checkpoint"]["id"],
        sealed[1].id.to_string(),
        "{report}"
    );
    let after = signer.seal(1, 3).await?;
    assert_eq!(
        after[2].parsed()?.key_fingerprint,
        signer.key.fingerprint()?
    );
    assert_eq!(
        signer.verification()?["status"],
        "intact",
        "both keys are trusted"
    );

    // Without the old public key, the first checkpoint of the old key is refused: a key is never
    // trusted because the ledger holds it.
    let signer = signer.restarted(&[])?;
    let mut sql = signer.store.sql().await?;
    assert_eq!(
        entries_of(&mut sql, KEY_ADDED).await?,
        2,
        "both keys are in the ledger"
    );
    let report = signer.assert_broken(sealed[0].seq, UNTRUSTED_KEY, "no previous key")?;
    assert_eq!(
        report["first_broken"]["id"],
        sealed[0].id.to_string(),
        "{report}"
    );

    // The control: with the old public key again, the same ledger verifies.
    let signer = signer.restarted(&[&old])?;
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(
        report["latest_checkpoint"]["id"],
        after[2].id.to_string(),
        "{report}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_unreadable_object_store_never_reports_intact(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "unreadable", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    assert_eq!(signer.verification()?["status"], "intact");
    let store = &signer.store.object_store;
    let answer = || {
        signer
            .server
            .with_session("GET", VERIFICATION, &signer.auditor)
    };

    // The store answers 500 for the checkpoints, then has no bucket: an error each time.
    store.refuse_when(|call| call.key.starts_with(OUTSIDE));
    let failing = answer()?;
    assert!(
        failing.status >= 500,
        "{}: {}",
        failing.status,
        failing.body
    );
    assert!(!failing.body.contains("intact"), "{}", failing.body);
    store.refuse_nothing();
    assert_eq!(
        signer.verification()?["status"],
        "intact",
        "the store answers again"
    );

    store.set_bucket_exists(false);
    let missing = answer()?;
    assert!(
        missing.status >= 500,
        "{}: {}",
        missing.status,
        missing.body
    );
    assert!(!missing.body.contains("intact"), "{}", missing.body);
    store.set_bucket_exists(true);
    assert_eq!(
        signer.verification()?["status"],
        "intact",
        "the bucket is back"
    );
    Ok(())
}
