//! Story 4.11 continuity tests (`test-db` step; AC 4): the job never seals a ledger that lacks the
//! head of the newest outside checkpoint, and `armoury ledger record-restore` records a database
//! restore, which looks the same, before a new checkpoint is signed.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_as, query_scalar, raw_sql};

use crate::blackbox::{
    TestResult,
    checkpoints::{
        CHECKPOINT_SIGNED, DIFFERS_OUTSIDE, ENDS_BEFORE, RESTORE_RECORDED, Sealed, checkpoints,
        entries_of, outside,
        signer::Signer,
        statement::{Head, head, remove_from},
    },
};

/// A ledger with two checkpoints, both outside too: the second names the last of three facts.
async fn two_checkpoints(superuser: &PgPool, label: &str) -> TestResult<(Signer, Vec<Sealed>)> {
    let signer = Signer::start(superuser, label, &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(3, 2).await?;
    Ok((signer, sealed))
}

/// `head` as a statement and a restore entry name an entry.
fn named(head: &Head) -> Value {
    json!({ "seq": head.seq, "id": head.id, "hash": head.hash })
}

async fn count(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM evidence.ledger")
        .fetch_one(sql)
        .await?)
}

#[sqlx::test(migrations = false)]
async fn a_ledger_without_the_outside_head_is_not_sealed(superuser: PgPool) -> TestResult {
    let (signer, sealed) = two_checkpoints(&superuser, "continuity").await?;
    let store = &signer.store.object_store;
    let (kept, written) = (outside(store), store.writes().len());
    let mut sql = signer.store.sql().await?;

    // A superuser removes the tail from the head that the newest outside checkpoint names.
    let lost = sealed[1].parsed()?.head_seq;
    assert!(
        remove_from(&mut sql, lost).await? >= 2,
        "the head and its checkpoint entry"
    );
    let run = signer.checkpoint()?;
    assert!(
        run.refused_with(&[ENDS_BEFORE]),
        "{:?}:\n{}",
        run.code,
        run.output
    );
    assert_eq!(
        count(&mut sql).await?,
        lost - 1,
        "the refused run appends nothing"
    );

    // New entries make the ledger longer than before and hold other entries at the outside head.
    signer.add_facts(5).await?;
    let again = signer.checkpoint()?;
    assert!(
        again.refused_with(&[DIFFERS_OUTSIDE]),
        "{:?}:\n{}",
        again.code,
        again.output
    );
    assert_eq!(
        checkpoints(&mut sql).await?,
        sealed[..1],
        "no new checkpoint entry"
    );
    assert_eq!(outside(store), kept, "no new outside object");
    assert_eq!(
        store.writes().len(),
        written,
        "no write was tried: {:?}",
        store.writes()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_chain_that_breaks_after_the_outside_head_is_not_sealed(superuser: PgPool) -> TestResult {
    let (signer, sealed) = two_checkpoints(&superuser, "chain-after").await?;
    signer.add_facts(1).await?;
    let store = &signer.store.object_store;
    let (kept, written) = (outside(store), store.writes().len());
    let mut sql = signer.store.sql().await?;

    // A superuser changes the newest fact and recomputes nothing: the outside head still holds.
    let changed = head(&mut sql, None).await?.seq;
    raw_sql(sqlx::AssertSqlSafe(format!(
        "SET session_replication_role = replica; \
         UPDATE evidence.ledger SET payload = '{{\"n\": \"forged\"}}' WHERE seq = {changed}; \
         SET session_replication_role = origin;"
    )))
    .execute(&mut sql)
    .await?;
    let run = signer.checkpoint()?;
    let at = format!("the chain does not verify at entry {changed}");
    assert!(run.refused_with(&[&at]), "{:?}:\n{}", run.code, run.output);
    assert_eq!(
        checkpoints(&mut sql).await?,
        sealed,
        "no new checkpoint entry"
    );
    assert_eq!(outside(store), kept, "no new outside object");
    assert_eq!(store.writes().len(), written, "{:?}", store.writes());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn record_restore_names_the_lost_checkpoint_and_seals_the_restored_ledger(
    superuser: PgPool,
) -> TestResult {
    let (signer, sealed) = two_checkpoints(&superuser, "restore").await?;
    let store = &signer.store.object_store;
    let mut sql = signer.store.sql().await?;
    let before = count(&mut sql).await?;

    // The ledger holds the outside head: there is no restore to record.
    let needless = signer.record_restore("no restore happened")?;
    assert!(
        needless.refused_with(&["there is no restore to record"]),
        "{:?}:\n{}",
        needless.code,
        needless.output
    );
    assert_eq!(
        count(&mut sql).await?,
        before,
        "a refused command appends nothing"
    );

    // The database goes back to its state after the first checkpoint, as a restored backup.
    let lost_head = head(&mut sql, Some(sealed[1].parsed()?.head_seq)).await?;
    let restored_seq = sealed[0].seq;
    remove_from(&mut sql, restored_seq + 1).await?;
    let restored_head = head(&mut sql, None).await?;
    assert_eq!(restored_head.seq, restored_seq);
    let report = signer.verification()?;
    assert_eq!(report["status"], "broken", "{report}");
    let reason = report["first_broken"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains(ENDS_BEFORE), "{report}");

    // The restore needs its reason.
    for args in [
        vec!["record-restore"],
        vec!["record-restore", "--reason", ""],
    ] {
        let run = signer.store.settings.ledger(&signer.env, &args)?;
        assert!(
            run.refused_with(&["--reason <text>"]),
            "{args:?}: {:?}:\n{}",
            run.code,
            run.output
        );
    }
    assert_eq!(entries_of(&mut sql, RESTORE_RECORDED).await?, 0);

    let why = "restored from the backup of 12 December";
    let run = signer.record_restore(why)?;
    assert_eq!(run.code, Some(0), "record-restore:\n{}", run.output);
    assert_eq!(entries_of(&mut sql, RESTORE_RECORDED).await?, 1);

    // One entry names the lost outside checkpoint, the restored head and the reason.
    let (seq, payload): (i64, String) = query_as(
        "SELECT seq, payload::text FROM evidence.ledger WHERE entry_type = $1 ORDER BY seq",
    )
    .bind(RESTORE_RECORDED)
    .fetch_one(&mut sql)
    .await?;
    let payload: Value = serde_json::from_str(&payload)?;
    assert_eq!(
        seq,
        restored_seq + 1,
        "the first entry after the restored head"
    );
    assert_eq!(payload["reason"], why, "{payload}");
    assert_eq!(
        payload["lost_checkpoint"]["key"],
        sealed[1].outside_keys()?.0,
        "{payload}"
    );
    assert_eq!(
        payload["lost_checkpoint"]["head"],
        named(&lost_head),
        "{payload}"
    );
    assert_eq!(payload["restored_head"], named(&restored_head), "{payload}");

    // A new checkpoint seals the restore entry; the lost checkpoint stays outside the database.
    let now = checkpoints(&mut sql).await?;
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(now[0], sealed[0]);
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 2);
    assert_eq!(
        now[1].parsed()?.head_seq,
        seq,
        "the new checkpoint names the restore entry"
    );
    let expected: Vec<(String, Vec<u8>)> = [&sealed[0], &sealed[1], &now[1]]
        .into_iter()
        .map(Sealed::outside_objects)
        .collect::<TestResult<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(
        outside(store),
        expected,
        "the newest outside key is the new checkpoint"
    );

    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(
        report["latest_checkpoint"]["id"],
        now[1].id.to_string(),
        "{report}"
    );
    assert_eq!(report["uncovered_entries"], 0, "{report}");

    // The restore is recorded once: the ledger now holds the newest outside head.
    let before = count(&mut sql).await?;
    let second = signer.record_restore(why)?;
    assert!(
        second.refused_with(&["there is no restore to record"]),
        "{:?}:\n{}",
        second.code,
        second.output
    );
    assert_eq!(count(&mut sql).await?, before, "{}", second.output);

    // The ledger works as before: the next run seals the next entry.
    assert_eq!(signer.seal(1, 3).await?.len(), 3);
    Ok(())
}
