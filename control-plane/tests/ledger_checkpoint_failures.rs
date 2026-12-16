//! Story 4.11 failure tests (`test-db` step; AC 4): a signing failure, a new signature that does
//! not verify or a failed outside write keeps the previous checkpoint in force, shows as the
//! health warning `checkpoint` and is retried; no unsigned checkpoint is written and no outside
//! object is replaced.

use sqlx::PgPool;

use crate::blackbox::{
    TestResult,
    bundle::Workspace,
    checkpoints::{
        CHECKPOINT_SIGNED, INTERVAL, OUTSIDE, OUTSIDE_UNVERIFIED, UNTRUSTED_KEY, checkpoints,
        entries_of,
        key::{COSIGN, REFUSAL, SigningKey, WrappedCosign, verifies},
        outside,
        signer::Signer,
    },
    s3_stub::Call,
};

/// A control plane that runs the checkpoint job each 2 s with a cosign that the test can stop;
/// `refusing`: that cosign signs nothing from the start.
async fn start_wrapped(
    superuser: &PgPool,
    label: &str,
    refusing: bool,
) -> TestResult<(Signer, WrappedCosign)> {
    let work = Workspace::create(label)?;
    let cosign = WrappedCosign::create(&work)?;
    cosign.refuse_signing(refusing)?;
    let key = SigningKey::generated(&work, "signing")?;
    let settings = [
        (COSIGN, cosign.path.display().to_string()),
        (INTERVAL, "2s".to_owned()),
    ];
    let signer = Signer::start_with(superuser, label, work, key, &settings).await?;
    Ok((signer, cosign))
}

/// A PUT of a statement object; the signature object of a checkpoint is written before it.
fn statement_put(call: &Call<'_>) -> bool {
    call.method == "PUT" && call.key.starts_with(OUTSIDE) && call.key.ends_with("Z.json")
}

fn keys(objects: Vec<(String, Vec<u8>)>) -> Vec<String> {
    objects.into_iter().map(|(key, _)| key).collect()
}

#[sqlx::test(migrations = false)]
async fn a_signing_failure_keeps_the_previous_checkpoint_and_is_retried(
    superuser: PgPool,
) -> TestResult {
    // Signing fails from the first start: the ledger verifies, and no checkpoint covers an entry.
    let (signer, cosign) = start_wrapped(&superuser, "signing-fails", true).await?;
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
    assert!(message.contains(REFUSAL), "{message}");
    let mut sql = signer.store.sql().await?;
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert!(report["latest_checkpoint"].is_null(), "{report}");
    assert_eq!(report["uncovered_entries"], report["entries"], "{report}");
    assert!(report["entries"].as_i64() >= Some(1), "{report}");
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 0);
    assert_eq!(outside(&signer.store.object_store), Vec::new());

    cosign.refuse_signing(false)?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(signer.checkpoint_warning_becomes(false)?, None);

    cosign.refuse_signing(true)?;
    signer.add_facts(1).await?;
    // The health report says why the last attempt failed.
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
    assert!(message.contains(REFUSAL), "{message}");

    // No unsigned checkpoint: the ledger and the object store hold the first checkpoint only.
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

    // The job verifies its new signature before the append: one that fails is never written.
    // NOTE: the newest outside checkpoint still passes: its verification is cached since its seal.
    cosign.refuse_verifying(true)?;
    signer.add_facts(1).await?;
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();
    for part in ["the new checkpoint", UNTRUSTED_KEY] {
        assert!(message.contains(part), "the warning says {part}: {message}");
    }
    assert_eq!(checkpoints(&mut sql).await?, second);
    let both: Vec<(String, Vec<u8>)> = [second[0].outside_objects()?, second[1].outside_objects()?]
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(outside(&signer.store.object_store), both);
    cosign.refuse_verifying(false)?;
    let third = signer.sealed(3).await?;
    assert_eq!(third.len(), 3, "{third:?}");
    assert_eq!(third[2].parsed()?.head_seq, second[1].seq + 1, "{third:?}");
    let (statement, signature) = (third[2].statement.as_bytes(), third[2].signature.as_bytes());
    assert!(
        verifies(&signer.key.public, statement, signature)?,
        "{third:?}"
    );
    assert_eq!(signer.checkpoint_warning_becomes(false)?, None);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_outside_write_is_written_from_the_ledger(superuser: PgPool) -> TestResult {
    let (signer, cosign) = start_wrapped(&superuser, "write-fails", false).await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");

    // The signature object is written, then the store fails the statement object.
    let store = &signer.store.object_store;
    store.refuse_when(statement_put);
    signer.add_facts(1).await?;
    let message = signer.checkpoint_warning_becomes(true)?.unwrap_or_default();

    // The checkpoint is in the ledger, signed; outside, its statement is missing.
    let mut sql = signer.store.sql().await?;
    let sealed = checkpoints(&mut sql).await?;
    assert_eq!(
        sealed.len(),
        2,
        "appended before the outside write: {sealed:?}"
    );
    let (statement_key, signature_key) = sealed[1].outside_keys()?;
    let why = format!("answered 500 Internal Server Error for {statement_key}");
    for part in [why.as_str(), "previous checkpoint stays in force"] {
        assert!(message.contains(part), "the warning says {part}: {message}");
    }
    assert!(
        !keys(outside(store)).contains(&statement_key),
        "the store refused the statement"
    );
    assert!(
        keys(outside(store)).contains(&signature_key),
        "the signature object is written first"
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

    // The same unfinished write, then the control plane stops before the store answers again.
    store.refuse_when(statement_put);
    signer.add_facts(1).await?;
    signer.checkpoint_warning_becomes(true)?;
    let unfinished = checkpoints(&mut sql).await?;
    assert_eq!(unfinished.len(), 3, "{unfinished:?}");
    let (statement_key, signature_key) = unfinished[2].outside_keys()?;
    let outside_keys = keys(outside(store));
    assert!(!outside_keys.contains(&statement_key), "{outside_keys:?}");
    assert!(outside_keys.contains(&signature_key), "{outside_keys:?}");
    let imports = |cosign: &WrappedCosign| -> TestResult<usize> {
        let calls = cosign.arguments()?;
        let import = |line: &&str| line.starts_with("import-key-pair ");
        Ok(calls.lines().filter(import).count())
    };
    let imported = imports(&cosign)?;
    let mut signer = signer;
    signer.server.stop();
    signer.store.object_store.refuse_nothing();

    // A restart does not wait a day for the next checkpoint: it writes the missing object at once.
    let signer = signer.restarted_with(&[], &[(INTERVAL, "24h".to_owned())])?;
    assert_eq!(signer.sealed(3).await?, unfinished, "nothing new is signed");
    let store = &signer.store.object_store;
    let expected: Vec<(String, Vec<u8>)> = expected
        .into_iter()
        .chain(unfinished[2].outside_objects()?)
        .collect();
    assert_eq!(outside(store), expected, "{:?}", store.writes());
    assert_eq!(
        imports(&cosign)?,
        imported + 1,
        "the restart keeps the cosign of the first start"
    );
    // The interval of the restart holds: a new entry gets no checkpoint within two old intervals.
    signer.add_facts(1).await?;
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 3);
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

    // Nothing is replaced: the statement key still holds the other writer's bytes.
    let mut sql = signer.store.sql().await?;
    let sealed = checkpoints(&mut sql).await?;
    assert_eq!(
        sealed.len(),
        2,
        "the checkpoint is in the ledger: {sealed:?}"
    );
    let [(statement_key, _), signature] = sealed[1].outside_objects()?;
    let taken =
        format!("the object {statement_key} exists with other content and is never replaced");
    assert!(
        run.refused_with(&[&taken]),
        "{:?}:\n{}",
        run.code,
        run.output
    );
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

    // A second run stops at the newest outside statement, which does not verify; nothing is replaced.
    let again = signer.checkpoint()?;
    assert!(
        again.refused_with(&[OUTSIDE_UNVERIFIED, &statement_key]),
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
    // The newest statement outside the database does not verify: reported at its ledger copy.
    signer.assert_broken(sealed[1].seq, OUTSIDE_UNVERIFIED, "other bytes outside")?;
    Ok(())
}
