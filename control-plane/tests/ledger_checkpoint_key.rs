//! Story 4.11 signing key tests (`test-db` step; AC 3): the control plane signs with the key of
//! the mounted Secret (chart-made or an operator's cosign key), appends each public key in use to
//! the ledger one time and refuses to start without a usable key.

use std::time::Duration;

use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_as};

use crate::blackbox::{
    TestResult,
    bundle::Workspace,
    checkpoints::{
        CHECKPOINT_SIGNED, KEY_ADDED, entries_of,
        key::{CHART_KEY_FILE, KEY_DIR, PREVIOUS_KEYS, SigningKey, der_of, verifies},
        signer::Signer,
        wait_sealed,
    },
    database::Store,
};

/// The key entries in chain order: (seq, subject, payload).
async fn key_entries(sql: &mut PgConnection) -> TestResult<Vec<(i64, String, Value)>> {
    let rows: Vec<(i64, String, String)> = query_as(
        "SELECT seq, subject, payload::text FROM evidence.ledger WHERE entry_type = $1 ORDER BY seq",
    )
    .bind(KEY_ADDED)
    .fetch_all(sql)
    .await?;
    rows.into_iter()
        .map(|(seq, subject, payload)| Ok((seq, subject, serde_json::from_str(&payload)?)))
        .collect()
}

/// Asserts that `entry` records the public key of `key`: its PEM, its fingerprint and the mode.
fn assert_records(entry: &(i64, String, Value), key: &SigningKey) -> TestResult {
    let (_, subject, payload) = entry;
    let fingerprint = key.fingerprint()?;
    assert_eq!(*subject, format!("key:{fingerprint}"));
    assert_eq!(payload["fingerprint"], fingerprint, "{payload}");
    assert_eq!(payload["mode"], "key", "{payload}");
    let recorded = der_of(payload["public_key"].as_str().unwrap_or_default())?;
    assert_eq!(
        recorded,
        der_of(&key.public_pem()?)?,
        "the PEM public key: {payload}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn each_public_key_in_use_is_appended_once(superuser: PgPool) -> TestResult {
    let signer = Signer::start(&superuser, "key-entries", &[]).await?;
    let first = signer.sealed(1).await?;
    let mut sql = signer.store.sql().await?;
    let entries = key_entries(&mut sql).await?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_records(&entries[0], &signer.key)?;
    assert!(
        entries[0].0 < first[0].seq,
        "the key is recorded before its first signature"
    );

    // A restart with the same key records nothing new.
    let signer = signer.restarted(&[])?;
    signer.seal(1, 2).await?;
    assert_eq!(
        key_entries(&mut sql).await?,
        entries,
        "one entry for one key"
    );

    // A rotation: the new key is recorded at the start, and the entry of the old key stays.
    let next = SigningKey::generated(&signer.work, "next")?;
    let (signer, old) = signer.rotated(next, true)?;
    let mut recorded = Vec::new();
    for _ in 0..240 {
        recorded = key_entries(&mut sql).await?;
        if recorded.len() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert_eq!(recorded.len(), 2, "{recorded:?}\n{}", signer.server.log());
    assert_eq!(recorded[0], entries[0]);
    assert_records(&recorded[0], &old)?;
    assert_records(&recorded[1], &signer.key)?;
    // The new key signs from now on.
    signer.seal(1, 3).await?;
    let sealed = signer.sealed(3).await?;
    assert_eq!(
        sealed[2].parsed()?.key_fingerprint,
        signer.key.fingerprint()?
    );
    assert_eq!(sealed[1].parsed()?.key_fingerprint, old.fingerprint()?);
    assert_eq!(key_entries(&mut sql).await?.len(), 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_operator_cosign_key_signs_the_checkpoints(superuser: PgPool) -> TestResult {
    let work = Workspace::create("operator-key")?;
    let key = SigningKey::operator(&work, "signing")?;
    let signer = Signer::start_with(&superuser, "operator-key", work, key, &[]).await?;
    assert_eq!(signer.sealed(1).await?.len(), 1);
    // The command reads the same Secret layout.
    signer.seal(1, 2).await?;

    let chart_key = SigningKey::generated(&signer.work, "chart")?;
    for checkpoint in signer.sealed(2).await? {
        assert_eq!(
            checkpoint.parsed()?.key_fingerprint,
            signer.key.fingerprint()?
        );
        let (statement, signature) = (
            checkpoint.statement.as_bytes(),
            checkpoint.signature.as_bytes(),
        );
        assert!(
            verifies(&signer.key.public, statement, signature)?,
            "cosign.pub verifies it"
        );
        assert!(
            !verifies(&chart_key.public, statement, signature)?,
            "another key does not"
        );
    }
    let mut sql = signer.store.sql().await?;
    let entries = key_entries(&mut sql).await?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_records(&entries[0], &signer.key)?;
    let report = signer.verification()?;
    assert_eq!(report["status"], "intact", "{report}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_missing_or_unreadable_key_refuses_the_start(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "key-refused").await?;
    let work = Workspace::create("key-refused")?;
    let good = SigningKey::generated(&work, "good")?;
    let no_key = work.folder("not-a-key")?;
    std::fs::write(no_key.join(CHART_KEY_FILE), "not a key\n")?;
    let wrong_password = SigningKey::operator(&work, "wrong-password")?;
    std::fs::write(
        wrong_password.dir.join("cosign.password"),
        "not the password",
    )?;
    let no_password = SigningKey::operator(&work, "no-password")?;
    std::fs::remove_file(no_password.dir.join("cosign.password"))?;
    let folder = |path: &std::path::Path| (KEY_DIR, Some(path.display().to_string()));
    let bad_block = "-----BEGIN PUBLIC KEY-----\nbm8ga2V5\n-----END PUBLIC KEY-----\n".to_owned();

    // (the case, the settings on top of a good key, what only its message holds)
    let cases = [
        (
            "no folder",
            vec![folder(&work.path.join("absent"))],
            "the folder: ",
        ),
        (
            "an empty folder",
            vec![folder(&work.folder("empty")?)],
            "it holds neither cosign.key nor signing-key.pem",
        ),
        (
            "a file that is no key",
            vec![folder(&no_key)],
            "cosign import-key-pair: ",
        ),
        (
            "a cosign key with a wrong password",
            vec![folder(&wrong_password.dir)],
            "cosign public-key: ",
        ),
        (
            "a cosign key without its password",
            vec![folder(&no_password.dir)],
            "cosign.password: ",
        ),
        (
            "no setting for the folder",
            vec![(KEY_DIR, None)],
            "ARMOURY_SIGNING_KEY_DIR is not set",
        ),
        (
            "a previous public key that is no key",
            vec![(PREVIOUS_KEYS, Some(bad_block))],
            "ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS: ",
        ),
    ];
    let fragments = cases.clone().map(|(_, _, names)| names);
    let mut secrets = vec!["not the password"];
    for key in [&good, &wrong_password, &no_password] {
        secrets.extend(key.secrets.iter().map(String::as_str));
    }
    for (what, env, names) in cases {
        let mut settings = store.settings.clone();
        settings.serve_env.extend(good.env(&[])?);
        settings.serve_env.extend(env);
        let run = settings.serve_to_exit(Duration::from_secs(30))?;
        // A refusal by the binary itself: not a panic (101) and not a signal (no code).
        assert_eq!(run.code, Some(1), "{what}:\n{}", run.output);
        let signing = run.output.to_lowercase().contains("signing");
        assert!(signing, "{what}:\n{}", run.output);
        let named: Vec<&str> = fragments
            .into_iter()
            .filter(|fragment| run.output.contains(fragment))
            .collect();
        assert_eq!(named, [names], "{what}: its reason only:\n{}", run.output);
        assert!(
            !secrets.iter().any(|secret| run.output.contains(secret)),
            "{what}: the output holds key material"
        );
    }
    // A refused start signs nothing and records no key.
    let mut sql = store.sql().await?;
    assert_eq!(entries_of(&mut sql, KEY_ADDED).await?, 0);
    assert_eq!(entries_of(&mut sql, CHECKPOINT_SIGNED).await?, 0);

    // The control: the same store with the good key serves and signs.
    store.settings.serve_env.extend(good.env(&[])?);
    let server = store.settings.serve()?;
    assert_eq!(wait_sealed(&store, &server, 1).await?.len(), 1);
    Ok(())
}
