//! Story 4.11 trust tests (`test-db` step; AC 5): verification trusts only the mounted key and the
//! chart's previous public keys, never a key because the ledger holds it, and it never reports
//! `intact` when it cannot read the checkpoints outside the database.

use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    checkpoints::{
        CHECKPOINT_SIGNED, KEY_ADDED, OUTSIDE, OUTSIDE_UNVERIFIED, UNTRUSTED_KEY, VERIFICATION,
        entries_of, key::SigningKey, signer::Signer,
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
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(signer.verification()?["status"], "intact");
    let store = &signer.store.object_store;
    let assert_an_error = |what: &str| -> TestResult {
        let answer = signer
            .server
            .with_session("GET", VERIFICATION, &signer.auditor)?;
        let (status, body) = (answer.status, &answer.body);
        assert!(status >= 500, "{what}: {status}: {body}");
        assert!(!body.contains("intact"), "{what}: {body}");
        Ok(())
    };

    // The store answers 500 for the checkpoints, then only for a read after a good list, then has
    // no bucket: an error each time.
    store.refuse_when(|call| call.key.starts_with(OUTSIDE));
    assert_an_error("the list fails")?;
    store.refuse_when(|call| !call.list && call.method == "GET" && call.key.starts_with(OUTSIDE));
    assert_an_error("the read of a listed object fails")?;
    store.refuse_nothing();
    assert_eq!(
        signer.verification()?["status"],
        "intact",
        "the store answers again"
    );

    store.set_bucket_exists(false);
    assert_an_error("no bucket")?;
    store.set_bucket_exists(true);
    assert_eq!(
        signer.verification()?["status"],
        "intact",
        "the bucket is back"
    );

    // A genuine checkpoint under a later key is not the checkpoint of that key, and the ledger has
    // no entry of that time: an error, never `intact`, and the job signs nothing on top of it.
    let [(_, statement), (_, signature)] = first[0].outside_objects()?;
    let stray = format!("{OUTSIDE}9999-12-31T23:59:59.999999Z.json");
    store.put(&stray, &statement);
    store.put(&format!("{stray}.sigstore.json"), &signature);
    assert_an_error("a checkpoint under another key")?;
    let run = signer.checkpoint()?;
    let refused = run.refused_with(&[OUTSIDE_UNVERIFIED, &stray]);
    assert!(refused, "{:?}:\n{}", run.code, run.output);
    let mut sql = signer.store.sql().await?;
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 1);
    Ok(())
}
