//! Story 4.11 tamper tests (`test-db` step; AC 5): a superuser cannot recompute the chain, remove
//! its tail or add a checkpoint of another key without a `broken` report.

use serde_json::json;
use sqlx::{PgConnection, PgPool, query_as, raw_sql};

use crate::blackbox::{
    TestResult,
    checkpoints::{
        CHAIN_DIFFERS, CHECKPOINT_SIGNED, DIFFERS_OUTSIDE, ENDS_BEFORE, KEY_ADDED, MALFORMED,
        UNTRUSTED_KEY, checkpoints, entries_of,
        key::{SigningKey, signed, verifies},
        outside,
        signer::Signer,
        statement::{change_and_recompute, head, remove_from},
    },
    evidence::{Entry, append, assert_one_chain, entries},
};

/// Keeps a copy of the ledger as it is now (a superuser's own table).
async fn keep_copy(sql: &mut PgConnection) -> TestResult {
    raw_sql("CREATE TABLE public.ledger_copy AS TABLE evidence.ledger")
        .execute(sql)
        .await?;
    Ok(())
}

/// Puts the copy back; the ledger then verifies again.
async fn put_back(signer: &Signer, sql: &mut PgConnection, what: &str) -> TestResult {
    raw_sql(
        "SET session_replication_role = replica; DELETE FROM evidence.ledger; \
         INSERT INTO evidence.ledger SELECT * FROM public.ledger_copy; \
         SET session_replication_role = origin;",
    )
    .execute(sql)
    .await?;
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{what}, put back: {report}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_full_recompute_fails_at_the_first_checkpoint_after_the_change(
    superuser: PgPool,
) -> TestResult {
    let signer = Signer::start(&superuser, "recompute", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    signer.seal(2, 2).await?;
    let sealed = signer.seal(2, 3).await?;
    signer.add_facts(1).await?;
    let mut sql = signer.store.sql().await?;
    keep_copy(&mut sql).await?;
    assert_eq!(signer.verification()?["status"], "intact");
    let length = entries(&mut sql).await?.len();

    // A superuser changes a fact that the second checkpoint covers and recomputes every hash after it.
    let changed = sealed[0].seq + 1;
    let change = format!(
        "UPDATE evidence.ledger SET payload = '{{\"n\": \"forged\"}}' WHERE seq = {changed}"
    );
    change_and_recompute(&mut sql, &change, changed).await?;
    let rewritten = entries(&mut sql).await?;
    assert_one_chain(&rewritten);
    assert_eq!(rewritten.len(), length, "the rewrite keeps every entry");
    // The first checkpoint is before the change and still holds; the second is the first after it.
    let report = signer.assert_broken(sealed[1].seq, CHAIN_DIFFERS, "a recomputed chain")?;
    assert_eq!(
        report["first_broken"]["id"],
        sealed[1].id.to_string(),
        "{report}"
    );
    put_back(&signer, &mut sql, "a recomputed chain").await?;

    // The same rewrite, and the superuser also drops every checkpoint entry after the change and
    // fills the ledger again: only the checkpoint outside the database still shows it.
    remove_from(&mut sql, sealed[1].seq).await?;
    change_and_recompute(&mut sql, &change, changed).await?;
    for n in sealed[1].seq..=i64::try_from(length)? {
        append(&mut sql, &Entry::fact("fact:forged", json!({ "n": n }))).await?;
    }
    let refilled = entries(&mut sql).await?;
    assert_one_chain(&refilled);
    assert_eq!(refilled.len(), length, "as long as before");
    assert_eq!(
        checkpoints(&mut sql).await?,
        sealed[..1],
        "one checkpoint entry is left"
    );
    let outside_head = sealed[2].parsed()?.head_seq;
    signer.assert_broken(
        outside_head,
        DIFFERS_OUTSIDE,
        "a rewrite without its checkpoints",
    )?;
    put_back(&signer, &mut sql, "a rewrite without its checkpoints").await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_removed_tail_ends_before_the_newest_outside_checkpoint(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "tail", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(2, 2).await?;
    signer.add_facts(1).await?;
    let mut sql = signer.store.sql().await?;
    keep_copy(&mut sql).await?;
    assert_eq!(signer.verification()?["status"], "intact");

    // The entry that the newest outside checkpoint names: the removed tails start at or below it
    // (a tail that starts above it is inside the stated limit of AC 6).
    let named = head(&mut sql, Some(sealed[1].parsed()?.head_seq)).await?;
    let tails = [
        ("the head and all after it", named.seq),
        ("the facts of the second checkpoint", sealed[0].seq + 1),
        ("every checkpoint entry", sealed[0].seq),
    ];
    for (what, from) in tails {
        let removed = remove_from(&mut sql, from).await?;
        assert!(
            removed >= 3,
            "{what}: the newest entries and the newest checkpoint entry"
        );
        assert_one_chain(&entries(&mut sql).await?);
        // The report names the entry that the ledger must hold.
        let report = signer.assert_broken(named.seq, ENDS_BEFORE, what)?;
        assert_eq!(report["first_broken"]["id"], named.id, "{what}: {report}");
        put_back(&signer, &mut sql, what).await?;
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_checkpoint_signed_with_another_key_is_refused(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "other-key", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(1, 2).await?;
    assert_eq!(signer.verification()?["status"], "intact");
    let mut sql = signer.store.sql().await?;

    // The forger's statement is the newest real one with the forger's fingerprint and a later time
    // (so its keys outside are new); cosign verifies its signature with the forger's key.
    let forger = SigningKey::operator(&signer.work, "forger")?;
    let (trusted, other) = (signer.key.fingerprint()?, forger.fingerprint()?);
    let real = &sealed[1];
    assert_eq!(real.statement.matches(&trusted).count(), 1, "{real:?}");
    let made_at = real.parsed()?.made_at;
    assert_eq!(real.statement.matches(&made_at).count(), 1, "{real:?}");
    let statement = real
        .statement
        .replace(&trusted, &other)
        .replace(&made_at, "2099-01-01T00:00:00.000000Z");
    let signature = signed(&forger, statement.as_bytes())?;
    assert!(verifies(
        &forger.public,
        statement.as_bytes(),
        signature.as_bytes()
    )?);

    // As a superuser: the forger's public key and the checkpoint, each as the control plane's own
    // entry of that type looks (subject, actor, tool versions).
    let like =
        async |sql: &mut PgConnection, entry_type: &str| -> TestResult<(String, String, String)> {
            Ok(query_as(
                "SELECT subject, actor, tool_versions::text FROM evidence.ledger \
             WHERE entry_type = $1 ORDER BY seq DESC LIMIT 1",
            )
            .bind(entry_type)
            .fetch_one(sql)
            .await?)
        };
    let (key_subject, key_actor, key_versions) = like(&mut sql, KEY_ADDED).await?;
    let key_payload =
        json!({ "public_key": forger.public_pem()?, "fingerprint": other, "mode": "key" });
    let forger_subject = key_subject.replace(&trusted, &other);
    let key_entry = Entry {
        entry_type: KEY_ADDED,
        tool_versions: serde_json::from_str(&key_versions)?,
        actor: &key_actor,
        ..Entry::fact(&forger_subject, key_payload)
    };
    append(&mut sql, &key_entry).await?;
    let (subject, actor, versions) = like(&mut sql, CHECKPOINT_SIGNED).await?;
    let forged = Entry {
        entry_type: CHECKPOINT_SIGNED,
        tool_versions: serde_json::from_str(&versions)?,
        actor: &actor,
        ..Entry::fact(
            &subject,
            json!({ "statement": statement, "signature": signature }),
        )
    };
    let forged_id = append(&mut sql, &forged).await?;
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 3);
    assert_one_chain(&entries(&mut sql).await?);

    // The ledger holds the forger's key, and verification still refuses that checkpoint.
    let forged_seq = head(&mut sql, None).await?.seq;
    let report = signer.assert_broken(forged_seq, UNTRUSTED_KEY, "a checkpoint of another key")?;
    assert_eq!(
        report["first_broken"]["id"],
        forged_id.to_string(),
        "{report}"
    );
    // The job refuses the forged entry before it writes it: nothing of the forgery goes outside.
    let store = &signer.store.object_store;
    let puts = store.writes().len();
    let run = signer.checkpoint()?;
    assert!(
        run.refused_with(&[UNTRUSTED_KEY]),
        "{:?}:\n{}",
        run.code,
        run.output
    );
    assert_eq!(outside(store).len(), 4, "{:?}", store.writes());
    assert_eq!(store.writes().len(), puts, "{:?}", store.writes());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_malformed_checkpoint_entry_is_refused(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "malformed", &[]).await?;
    let sealed = signer.sealed(1).await?;
    assert_eq!(sealed.len(), 1, "{sealed:?}");
    let mut sql = signer.store.sql().await?;
    keep_copy(&mut sql).await?;
    let real = &sealed[0];

    // As a superuser: a checkpoint entry that is not exactly a statement and its signature.
    let extra = real.statement.replacen('{', "{\"extra\":1,", 1);
    let cases = [
        ("an empty payload", json!({})),
        ("no signature", json!({ "statement": real.statement })),
        (
            "a statement that is no JSON",
            json!({ "statement": "checkpoint", "signature": real.signature }),
        ),
        (
            "a statement with one more field",
            json!({ "statement": extra, "signature": real.signature }),
        ),
        (
            "one more payload field",
            json!({ "statement": real.statement, "signature": real.signature, "note": "x" }),
        ),
    ];
    for (what, payload) in cases {
        let forged = Entry {
            entry_type: CHECKPOINT_SIGNED,
            ..Entry::fact("ledger:forged", payload)
        };
        let id = append(&mut sql, &forged).await?;
        let report = signer.assert_broken(real.seq + 1, MALFORMED, what)?;
        assert_eq!(
            report["first_broken"]["id"],
            id.to_string(),
            "{what}: {report}"
        );
        put_back(&signer, &mut sql, what).await?;
    }
    Ok(())
}

/// As a superuser: appends a checkpoint entry with `statement` and `signature`; gives its `seq`.
async fn append_checkpoint(
    sql: &mut PgConnection,
    statement: &str,
    signature: &str,
) -> TestResult<i64> {
    let payload = json!({ "statement": statement, "signature": signature });
    let forged = Entry {
        entry_type: CHECKPOINT_SIGNED,
        ..Entry::fact("ledger:forged", payload)
    };
    append(sql, &forged).await?;
    Ok(head(sql, None).await?.seq)
}

#[sqlx::test(migrations = false)]
async fn an_older_checkpoint_appended_again_is_refused(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "replay", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(2, 2).await?;
    let mut sql = signer.store.sql().await?;
    assert_eq!(signer.verification()?["status"], "intact");

    // The newest checkpoint appended again after other entries covers none of them, so the report
    // counts them and the job, whose head entry is a checkpoint, is not idle: it seals them.
    let (newest, covered) = (&sealed[1], sealed[1].parsed()?.head_seq);
    assert_eq!(remove_from(&mut sql, covered + 1).await?, 1, "{sealed:?}");
    signer.add_facts(3).await?;
    let again = append_checkpoint(&mut sql, &newest.statement, &newest.signature).await?;
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["uncovered_entries"], 3, "{report}");
    assert_eq!(report["latest_checkpoint"]["head_seq"], covered, "{report}");
    let run = signer.checkpoint()?;
    assert_eq!(run.code, Some(0), "ledger checkpoint:\n{}", run.output);
    let now = checkpoints(&mut sql).await?;
    assert_eq!(now.len(), 3, "one new checkpoint entry: {now:?}");
    assert_eq!(now[2].parsed()?.head_seq, again, "{now:?}");
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["uncovered_entries"], 0, "{report}");

    // A genuine payload names a genuine head, but one that an earlier checkpoint already passed.
    let older = &sealed[0];
    let seq = append_checkpoint(&mut sql, &older.statement, &older.signature).await?;
    signer.assert_broken(seq, CHAIN_DIFFERS, "an older checkpoint appended again")?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_trusted_fingerprint_without_its_signature_is_refused(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "foreign-signature", &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    let sealed = signer.seal(2, 2).await?;
    let mut sql = signer.store.sql().await?;
    keep_copy(&mut sql).await?;
    assert_eq!(signer.verification()?["status"], "intact");

    // Each case names the trusted key, so the lookup passes and cosign itself refuses the signature.
    let forger = SigningKey::operator(&signer.work, "forger")?;
    let real = &sealed[1];
    let hash = real.parsed()?.head_hash;
    let changed = real.statement.replace(&hash, &"00".repeat(32));
    assert_ne!(changed, real.statement);
    let cases = [
        (
            "another head signed by another key",
            changed.clone(),
            signed(&forger, changed.as_bytes())?,
        ),
        (
            "a statement with the signature of another checkpoint",
            real.statement.clone(),
            sealed[0].signature.clone(),
        ),
    ];
    for (what, statement, signature) in cases {
        let seq = append_checkpoint(&mut sql, &statement, &signature).await?;
        signer.assert_broken(seq, UNTRUSTED_KEY, what)?;
        put_back(&signer, &mut sql, what).await?;
    }
    Ok(())
}
