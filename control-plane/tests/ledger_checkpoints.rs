//! Story 4.11 checkpoint tests (`test-db` step; AC 2, AC 4, AC 6): the job seals the chain head in
//! a signed `ledger.checkpoint_signed` entry, keeps the same bytes outside the database and never
//! replaces them, follows its interval, and the verification report names the latest checkpoint.

use std::time::Duration;

use sqlx::{PgConnection, PgPool, query_scalar};

use crate::blackbox::{
    Settings, TestResult,
    bundle::Workspace,
    checkpoints::{
        INTERVAL, OUTSIDE, Sealed, checkpoints,
        key::{SigningKey, verifies},
        outside,
        signer::Signer,
        statement::{follows_by, head},
    },
    evidence::{assert_one_chain, entries},
    s3_stub::S3Stub,
};

/// The entries of the ledger.
async fn count(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM evidence.ledger")
        .fetch_one(sql)
        .await?)
}

/// The two objects of each checkpoint, in key order.
fn objects_of(sealed: &[Sealed]) -> TestResult<Vec<(String, Vec<u8>)>> {
    let mut objects = Vec::new();
    for checkpoint in sealed {
        objects.extend(checkpoint.outside_objects()?);
    }
    Ok(objects)
}

/// Asserts an intact report that names `latest` as the latest checkpoint and `uncovered` newer entries.
async fn assert_named(
    signer: &Signer,
    sql: &mut PgConnection,
    latest: &Sealed,
    uncovered: i64,
) -> TestResult {
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["entries"], count(sql).await?, "{report}");
    assert_eq!(report["uncovered_entries"], uncovered, "{report}");
    let (checkpoint, statement) = (&report["latest_checkpoint"], latest.parsed()?);
    assert_eq!(checkpoint["id"], latest.id.to_string(), "{report}");
    assert_eq!(checkpoint["seq"], latest.seq, "{report}");
    assert_eq!(checkpoint["head_seq"], statement.head_seq, "{report}");
    // Story 5.5: the exact object, whose copy the offline command verifies.
    assert_eq!(
        checkpoint["object_key"],
        latest.outside_keys()?.0,
        "{report}"
    );
    let made_at = checkpoint["made_at"].as_str().unwrap_or_default();
    let same = follows_by(sql, &statement.made_at, made_at, "0").await?
        && follows_by(sql, made_at, &statement.made_at, "0").await?;
    assert!(same, "the time of the checkpoint: {report}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_checkpoint_seals_the_head_and_is_kept_outside_the_database(
    superuser: PgPool,
) -> TestResult {
    let signer = Signer::start(&superuser, "seal", &[]).await?;
    // A ledger without a checkpoint gets one at the start: no interval has to pass.
    assert_eq!(
        signer.sealed(1).await?.len(),
        1,
        "one checkpoint at the start"
    );
    signer.add_facts(3).await?;
    let run = signer.checkpoint()?;
    assert_eq!(run.code, Some(0), "ledger checkpoint:\n{}", run.output);
    let sealed = signer.sealed(2).await?;
    assert_eq!(sealed.len(), 2, "one more checkpoint: {sealed:?}");

    let mut sql = signer.store.sql().await?;
    let genesis = head(&mut sql, Some(1)).await?;
    for checkpoint in &sealed {
        // The statement names the entry before the checkpoint entry: all that the ledger then held.
        let named = head(&mut sql, Some(checkpoint.seq - 1)).await?;
        let statement = checkpoint.parsed()?;
        assert_eq!(
            (statement.head_seq, &statement.head_id, &statement.head_hash),
            (named.seq, &named.id, &named.hash),
            "the chain head: {statement:?}"
        );
        assert_eq!(
            statement.entries, named.seq,
            "the entry count: {statement:?}"
        );
        assert_eq!(
            (&statement.from, &statement.to),
            (&genesis.recorded_at, &named.recorded_at),
            "the covered time range: {statement:?}"
        );
        assert_eq!(statement.key_fingerprint, signer.key.fingerprint()?);
        // Fixed width (as the entry times), so the greatest outside key is the newest checkpoint.
        assert_eq!(
            statement.made_at.len(),
            named.recorded_at.len(),
            "{statement:?}"
        );
        assert!(
            follows_by(&mut sql, &statement.to, &statement.made_at, "0").await?,
            "made after its head: {statement:?}"
        );
    }
    assert!(
        sealed[0].parsed()?.made_at < sealed[1].parsed()?.made_at,
        "{sealed:?}"
    );

    // cosign verifies the stored bytes with the public key that it derived from the mounted key.
    let other = SigningKey::operator(&signer.work, "other")?;
    for checkpoint in &sealed {
        let (statement, signature) = (
            checkpoint.statement.as_bytes(),
            checkpoint.signature.as_bytes(),
        );
        assert!(
            verifies(&signer.key.public, statement, signature)?,
            "{checkpoint:?}"
        );
        assert!(
            !verifies(&other.public, statement, signature)?,
            "another key: {checkpoint:?}"
        );
        let changed = checkpoint
            .statement
            .replacen("\"entries\":", "\"entries\":1", 1);
        assert_ne!(changed, checkpoint.statement);
        assert!(
            !verifies(&signer.key.public, changed.as_bytes(), signature)?,
            "a changed statement"
        );
    }

    // Outside the database: the same bytes, written so that an existing object is never replaced.
    let store = &signer.store.object_store;
    assert_eq!(outside(store), objects_of(&sealed)?);
    let writes: Vec<(String, bool)> = store
        .writes()
        .into_iter()
        .filter(|(key, _)| key.starts_with(OUTSIDE))
        .collect();
    assert!(writes.len() >= 4, "{writes:?}");
    assert!(
        writes.iter().all(|(_, write_once)| *write_once),
        "every write carries `If-None-Match: *`: {writes:?}"
    );
    let removals: Vec<(String, String)> = store
        .object_calls()
        .into_iter()
        .filter(|(method, _)| method == "DELETE")
        .collect();
    assert_eq!(removals, Vec::new(), "no object is removed");

    // The checkpoint entries are part of the one chain, and the chain verifies.
    assert_one_chain(&entries(&mut sql).await?);
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");

    // A run with nothing new to seal makes no checkpoint.
    let before = count(&mut sql).await?;
    let idle = signer.checkpoint()?;
    assert_eq!(idle.code, Some(0), "an idle run:\n{}", idle.output);
    assert_eq!(
        count(&mut sql).await?,
        before,
        "an idle run appends nothing"
    );
    assert_eq!(outside(store), objects_of(&sealed)?);

    // Three runs at once (as the Pod's loop and the command can be) seal one head one time.
    signer.add_facts(1).await?;
    let fact = head(&mut sql, None).await?.seq;
    let runs: Vec<_> = (0..3)
        .map(|_| {
            let (settings, env) = (signer.store.settings.clone(), signer.env.clone());
            std::thread::spawn(move || settings.ledger(&env, &["checkpoint"]))
        })
        .collect();
    let mut outputs = Vec::new();
    for run in runs {
        let run = run.join().map_err(|_| "a checkpoint run panicked")??;
        assert_eq!(run.code, Some(0), "one of three runs:\n{}", run.output);
        outputs.push(run.output);
    }
    // Each run prints its outcome: one `Sealed { .. }`, and `Idle` for the two others.
    let sealing = outputs.iter().filter(|output| output.contains("Sealed {"));
    assert_eq!(sealing.count(), 1, "{outputs:?}");
    let after = checkpoints(&mut sql).await?;
    assert_eq!(after.len(), 3, "exactly one more checkpoint: {after:?}");
    assert_eq!(after[2].parsed()?.head_seq, fact, "{after:?}");
    assert_eq!(count(&mut sql).await?, before + 2, "the fact and its seal");
    assert_eq!(outside(store), objects_of(&after)?);
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_checkpoint_follows_each_interval_and_skips_an_idle_ledger(
    superuser: PgPool,
) -> TestResult {
    let interval = (INTERVAL, "3s".to_owned());
    let signer = Signer::start(&superuser, "interval", &[interval]).await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");

    // A new entry waits for the interval: its checkpoint is 3 s or more after the first.
    signer.add_facts(1).await?;
    let second = signer.sealed(2).await?;
    assert_eq!(second.len(), 2, "{second:?}");
    let mut sql = signer.store.sql().await?;
    let made = |sealed: &Sealed| sealed.parsed().map(|statement| statement.made_at);
    assert!(
        follows_by(
            &mut sql,
            &made(&second[0])?,
            &made(&second[1])?,
            "3 seconds"
        )
        .await?,
        "not before the interval: {second:?}"
    );

    // Two intervals without a new entry: the head is the latest checkpoint, so none is made.
    let idle_until: bool = query_scalar(
        "SELECT pg_sleep(greatest(0, extract(epoch FROM $1::timestamptz + interval '7 seconds' \
         - clock_timestamp()))) IS NOT NULL",
    )
    .bind(made(&second[1])?)
    .fetch_one(&mut sql)
    .await?;
    assert!(idle_until);
    assert_eq!(
        checkpoints(&mut sql).await?,
        second,
        "an idle ledger gets no checkpoint"
    );
    assert_eq!(outside(&signer.store.object_store), objects_of(&second)?);

    // The job still runs after an idle interval.
    signer.add_facts(1).await?;
    let third = signer.sealed(3).await?;
    assert_eq!(third.len(), 3, "{third:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_verification_names_the_latest_checkpoint_and_the_uncovered_entries(
    superuser: PgPool,
) -> TestResult {
    let signer = Signer::start(&superuser, "names", &[]).await?;
    let first = signer.sealed(1).await?;
    assert_eq!(first.len(), 1, "{first:?}");
    let mut sql = signer.store.sql().await?;

    // Nothing is newer than the first checkpoint entry.
    assert_named(&signer, &mut sql, &first[0], 0).await?;
    // The default interval is a day, so three new entries stay without a checkpoint.
    signer.add_facts(3).await?;
    assert_named(&signer, &mut sql, &first[0], 3).await?;

    let run = signer.checkpoint()?;
    assert_eq!(run.code, Some(0), "ledger checkpoint:\n{}", run.output);
    let second = signer.sealed(2).await?;
    assert_eq!(second.len(), 2, "{second:?}");
    assert_named(&signer, &mut sql, &second[1], 0).await?;
    signer.add_facts(1).await?;
    assert_named(&signer, &mut sql, &second[1], 1).await?;
    Ok(())
}

#[test]
fn an_invalid_checkpoint_interval_stops_the_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    let work = Workspace::create("interval-setting")?;
    let key = SigningKey::generated(&work, "signing")?;
    // A typing error must not turn the checkpoints off or make them daily without a message.
    for value in ["0", "0s", "24", "daily"] {
        let mut settings = Settings::without_database(&object_store.endpoint())?;
        settings.serve_env.extend(key.env(&[])?);
        settings.serve_env.push((INTERVAL, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(30))?;
        assert_eq!(run.code, Some(1), "{INTERVAL}={value}:\n{}", run.output);
        assert!(
            run.output.contains(INTERVAL),
            "{INTERVAL}={value}: the message names the setting:\n{}",
            run.output
        );
    }
    // The control: the same settings with an interval in the documented form serve.
    let mut env = key.env(&[])?;
    env.push((INTERVAL, Some("12h".to_owned())));
    let server = Settings::serve_without_database(&object_store.endpoint(), env)?;
    assert_eq!(server.get("/api/v1/healthz")?.status, 200);
    Ok(())
}
