//! Story 4.11 failure tests (`test-db` step; AC 4): a signing failure or a failed outside write
//! keeps the previous checkpoint in force, shows as the health warning `checkpoint` and is retried;
//! no unsigned checkpoint is written and no outside object is replaced.

use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    bundle::Workspace,
    checkpoints::{
        CHECKPOINT_SIGNED, INTERVAL, OUTSIDE, VERIFICATION, checkpoint_warning, checkpoints,
        entries_of,
        key::{COSIGN, REFUSAL, SigningKey, WrappedCosign, verifies},
        outside,
        signer::Signer,
    },
};

/// A control plane that runs the checkpoint job each 2 s with a cosign that the test can stop.
async fn start_wrapped(superuser: &PgPool, label: &str) -> TestResult<(Signer, WrappedCosign)> {
    let work = Workspace::create(label)?;
    let cosign = WrappedCosign::create(&work)?;
    let key = SigningKey::generated(&work, "signing")?;
    let settings = [
        (COSIGN, cosign.path.display().to_string()),
        (INTERVAL, "2s".to_owned()),
    ];
    let signer = Signer::start_with(superuser, label, work, key, &settings).await?;
    Ok((signer, cosign))
}

#[sqlx::test(migrations = false)]
async fn a_signing_failure_keeps_the_previous_checkpoint_and_is_retried(
    superuser: PgPool,
) -> TestResult {
    let (signer, cosign) = start_wrapped(&superuser, "signing-fails").await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(checkpoint_warning(&signer.server, &signer.auditor)?, None);

    cosign.refuse_signing(true)?;
    signer.add_facts(1).await?;
    // The health report says why the last attempt failed.
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
    assert!(message.contains(REFUSAL), "{message}");

    // No unsigned checkpoint: the ledger and the object store hold the first checkpoint only.
    let mut sql = signer.store.sql().await?;
    assert_eq!(checkpoints(&mut sql).await?, first);
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 1);
    let objects = outside(&signer.store.object_store);
    assert_eq!(objects, first[0].outside_objects()?.to_vec());
    // The previous checkpoint stays in force: the report names it and the entry that it does not cover.
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(
        report["latest_checkpoint"]["id"],
        first[0].id.to_string(),
        "{report}"
    );
    assert_eq!(report["uncovered_entries"], 1, "{report}");

    // The job tries again without a new entry or a restart, and the warning goes.
    cosign.refuse_signing(false)?;
    let second = signer.sealed(2).await?;
    assert_eq!(second.len(), 2, "{second:?}");
    assert_eq!(
        second[1].parsed()?.head_seq,
        first[0].seq + 1,
        "it seals the waiting entry"
    );
    let (statement, signature) = (
        second[1].statement.as_bytes(),
        second[1].signature.as_bytes(),
    );
    assert!(
        verifies(&signer.key.public, statement, signature)?,
        "{second:?}"
    );
    assert_eq!(signer.checkpoint_warning_becomes(false)?, None);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_outside_write_is_written_from_the_ledger(superuser: PgPool) -> TestResult {
    let (signer, _cosign) = start_wrapped(&superuser, "write-fails").await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");

    // The signature object is written, then the store fails the statement object.
    let store = &signer.store.object_store;
    store.refuse_when(|call| {
        call.method == "PUT" && call.key.starts_with(OUTSIDE) && call.key.ends_with("Z.json")
    });
    signer.add_facts(1).await?;
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
    assert!(!message.is_empty(), "the warning says why");

    // The checkpoint is in the ledger, signed; outside, its statement is missing.
    let mut sql = signer.store.sql().await?;
    let sealed = checkpoints(&mut sql).await?;
    assert_eq!(
        sealed.len(),
        2,
        "appended before the outside write: {sealed:?}"
    );
    let (statement_key, _) = sealed[1].outside_keys()?;
    let keys = |objects: Vec<(String, Vec<u8>)>| -> Vec<String> {
        objects.into_iter().map(|(key, _)| key).collect()
    };
    assert!(
        !keys(outside(store)).contains(&statement_key),
        "the store refused the statement"
    );
    assert!(
        store.writes().iter().any(|(key, _)| *key == statement_key),
        "the job tried to write {statement_key}: {:?}",
        store.writes()
    );
    // The newest checkpoint outside is the first, and the ledger holds its head.
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");

    // The next run writes the missing object from the ledger copy; it signs nothing new.
    store.refuse_nothing();
    assert_eq!(signer.sealed(2).await?, sealed);
    let expected: Vec<(String, Vec<u8>)> =
        [first[0].outside_objects()?, sealed[1].outside_objects()?]
            .into_iter()
            .flatten()
            .collect();
    assert_eq!(
        outside(store),
        expected,
        "the same bytes as the ledger entry"
    );
    assert_eq!(signer.checkpoint_warning_becomes(false)?, None);
    assert_eq!(
        entries_of(&mut sql, CHECKPOINT_SIGNED).await?,
        2,
        "no third checkpoint"
    );
    assert!(
        store
            .writes()
            .iter()
            .all(|(key, write_once)| !key.starts_with(OUTSIDE) || *write_once),
        "every write carries `If-None-Match: *`: {:?}",
        store.writes()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_outside_checkpoint_is_never_overwritten(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "taken", &[]).await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");

    // Another writer is first at each new statement key: the store then holds other bytes there.
    let store = &signer.store.object_store;
    let other = b"{\"not\":\"this checkpoint\"}";
    store.take_new_keys(
        |key| key.starts_with(OUTSIDE) && key.ends_with("Z.json"),
        other,
    );
    signer.add_facts(1).await?;
    let run = signer.checkpoint()?;
    assert!(run.refused_with(&[]), "{:?}:\n{}", run.code, run.output);

    // Nothing is replaced: the statement key still holds the other writer's bytes.
    let mut sql = signer.store.sql().await?;
    let sealed = checkpoints(&mut sql).await?;
    assert_eq!(
        sealed.len(),
        2,
        "the checkpoint is in the ledger: {sealed:?}"
    );
    let [(statement_key, _), signature] = sealed[1].outside_objects()?;
    let expected: Vec<(String, Vec<u8>)> = first[0]
        .outside_objects()?
        .into_iter()
        .chain([(statement_key.clone(), other.to_vec()), signature])
        .collect();
    assert_eq!(outside(store), expected, "{:?}", store.writes());
    assert!(
        store
            .writes()
            .iter()
            .any(|(key, write_once)| *key == statement_key && *write_once),
        "the run tried a write-once PUT of {statement_key}: {:?}",
        store.writes()
    );
    assert!(
        !store
            .object_calls()
            .iter()
            .any(|(method, _)| method == "DELETE"),
        "no object is removed"
    );

    // A second run fails the same way and still replaces nothing.
    let again = signer.checkpoint()?;
    assert!(
        again.refused_with(&[]),
        "{:?}:\n{}",
        again.code,
        again.output
    );
    assert_eq!(
        entries_of(&mut sql, CHECKPOINT_SIGNED).await?,
        2,
        "no third checkpoint"
    );
    assert_eq!(outside(store), expected, "{:?}", store.writes());
    // The newest statement outside the database does not verify, so the report is never `intact`.
    let response = signer
        .server
        .with_session("GET", VERIFICATION, &signer.auditor)?;
    let intact = response.status == 200 && response.json()?["status"] == "intact";
    assert!(!intact, "{}: {}", response.status, response.body);
    Ok(())
}
