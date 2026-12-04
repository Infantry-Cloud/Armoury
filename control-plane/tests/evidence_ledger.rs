//! Story 2.1 ledger tests (`test-db` step; AC 1, AC 8): `evidence.append` writes one hash chain in the
//! caller's transaction, concurrent appends do not fork the chain, and a correction is a new entry
//! that supersedes the original. The month partitions are in `maintenance.rs`.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{Entry, append, assert_one_chain, assert_time_follows_seq, entries},
};
use serde_json::json;
use sqlx::{AssertSqlSafe, Connection, PgPool, query, query_as, query_scalar, types::Uuid};

const WORKERS: usize = 8;
const APPENDS_PER_WORKER: usize = 25;
const PREFERENCE: &str = "INSERT INTO public.user_preferences (user_id, theme, single_key_shortcuts) \
     VALUES ('ledger-test', 'dark', true)";

#[sqlx::test(migrations = false)]
async fn append_chains_entries_in_the_callers_transaction(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "ledger").await?;
    let mut app = store.database.application().await?;

    // The entry shares the transaction of the data that it records: a rollback removes both.
    let mut transaction = app.begin().await?;
    query(PREFERENCE).execute(&mut *transaction).await?;
    let discarded = append(
        &mut transaction,
        &Entry::fact("preference:ledger-test", json!({"theme": "dark"})),
    )
    .await?;
    let visible: i64 = query_scalar("SELECT count(*) FROM evidence.ledger WHERE id = $1")
        .bind(discarded)
        .fetch_one(&mut *transaction)
        .await?;
    assert_eq!(visible, 1, "the entry is visible inside its transaction");
    transaction.rollback().await?;
    assert_eq!(entries(&mut app).await?, [], "a rollback leaves no entry");

    // An event that is itself the fact keeps its full content.
    let decision = json!({
        "decision": "not_affected",
        "justification": "the vulnerable code is not in the execute path",
        "finding": "CVE-2026-0001",
        "note": "größe ✓ \"quoted\" \\ line\nbreak",
    });
    let mut transaction = app.begin().await?;
    query(PREFERENCE).execute(&mut *transaction).await?;
    let first = append(
        &mut transaction,
        &Entry {
            entry_type: "triage.decision",
            subject: "finding:CVE-2026-0001@pkg:npm/left-pad@1.3.0",
            payload: Some(decision.clone()),
            payload_digest: None,
            tool_versions: json!({}),
            actor: "user:bootstrap-admin",
            supersedes: None,
        },
    )
    .await?;
    transaction.commit().await?;
    // Large content stays in the object store; the entry holds its digest.
    let digest = format!("sha256:{}", "ab".repeat(32));
    let versions = json!({"syft": "1.19.0", "grype": "0.87.0", "grype_db": "2026-12-01T08:00:00Z"});
    let second = append(
        &mut app,
        &Entry {
            entry_type: "scan.completed",
            subject: "artifact:registry.example/app@sha256:1234",
            payload: None,
            payload_digest: Some(&digest),
            tool_versions: versions.clone(),
            actor: "system:scan",
            supersedes: None,
        },
    )
    .await?;

    let stored = entries(&mut app).await?;
    assert_eq!(stored.len(), 2, "{stored:?}");
    assert_one_chain(&stored);
    assert_eq!([stored[0].id, stored[1].id], [first, second]);
    let labels = (stored[0].entry_type.as_str(), stored[0].actor.as_str());
    assert_eq!(labels, ("triage.decision", "user:bootstrap-admin"));
    assert_eq!(stored[1].payload, None, "large content is not in the entry");
    assert_eq!(stored[1].payload_digest.as_deref(), Some(digest.as_str()));
    let kept: (bool, bool) = query_as(
        "SELECT (SELECT payload = $1::jsonb FROM evidence.ledger WHERE id = $2), \
                (SELECT tool_versions = $3::jsonb FROM evidence.ledger WHERE id = $4)",
    )
    .bind(decision.to_string())
    .bind(first)
    .bind(versions.to_string())
    .bind(second)
    .fetch_one(&mut app)
    .await?;
    assert_eq!(
        kept,
        (true, true),
        "the fact and the tool versions are kept in full"
    );
    let saved: i64 =
        query_scalar("SELECT count(*) FROM public.user_preferences WHERE user_id = 'ledger-test'")
            .fetch_one(&mut app)
            .await?;
    assert_eq!(saved, 1, "the commit keeps the data with its entry");

    // UUIDv7 IDs and UTC entry times, both taken when the entry is appended.
    let (uuid_v7, id_time_matches, recent, time_type): (bool, bool, bool, String) = query_as(
        "SELECT bool_and(substr(id::text, 15, 1) = '7' AND substr(id::text, 20, 1) IN ('8', '9', 'a', 'b')), \
                bool_and(abs(('x' || substr(replace(id::text, '-', ''), 1, 12))::bit(48)::bigint \
                    - extract(epoch FROM recorded_at) * 1000) < 5000), \
                bool_and(recorded_at BETWEEN now() - interval '5 minutes' AND now() + interval '5 seconds'), \
                (SELECT data_type::text FROM information_schema.columns WHERE table_schema = 'evidence' \
                    AND table_name = 'ledger' AND column_name = 'recorded_at') \
         FROM evidence.ledger",
    )
    .fetch_one(&mut app)
    .await?;
    assert!(uuid_v7, "every ID is a UUID of version 7");
    assert!(
        id_time_matches,
        "the time in each ID is the entry time (within 5 s)"
    );
    assert!(recent, "the entry time is the time of the append");
    assert_eq!(time_type, "timestamp with time zone");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn concurrent_appends_form_one_chain(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "chain").await?;
    let mut workers = tokio::task::JoinSet::new();
    for worker in 0..WORKERS {
        let mut connection = store.database.application().await?;
        workers.spawn(async move {
            for number in 0..APPENDS_PER_WORKER {
                let subject = format!("worker:{worker}:{number}");
                let entry = Entry::fact(&subject, json!({"worker": worker, "number": number}));
                if number % 2 == 0 {
                    append(&mut connection, &entry).await?;
                    continue;
                }
                // Every second append stays open for a moment, so the other workers must wait.
                let mut transaction = connection.begin().await?;
                append(&mut transaction, &entry).await?;
                query("SELECT pg_sleep(0.005)")
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
            Ok::<(), sqlx::Error>(())
        });
    }
    while let Some(worker) = workers.join_next().await {
        worker??;
    }

    let mut sql = store.sql().await?;
    let stored = entries(&mut sql).await?;
    assert_eq!(stored.len(), WORKERS * APPENDS_PER_WORKER);
    assert_one_chain(&stored);
    assert_time_follows_seq(&mut sql).await?;
    for worker in 0..WORKERS {
        let expected: Vec<String> = (0..APPENDS_PER_WORKER)
            .map(|number| format!("worker:{worker}:{number}"))
            .collect();
        let prefix = format!("worker:{worker}:");
        let seen: Vec<&str> = stored
            .iter()
            .filter(|entry| entry.subject.starts_with(&prefix))
            .map(|entry| entry.subject.as_str())
            .collect();
        assert_eq!(
            seen, expected,
            "worker {worker}: each append once, in order"
        );
    }

    // A snapshot transaction does not see the committed head, so `append` refuses it.
    let mut app = store.database.application().await?;
    for level in ["REPEATABLE READ", "SERIALIZABLE"] {
        query(AssertSqlSafe(format!("BEGIN ISOLATION LEVEL {level}")))
            .execute(&mut app)
            .await?;
        let refused = append(&mut app, &Entry::fact("snapshot", json!({}))).await;
        query("ROLLBACK").execute(&mut app).await?;
        assert!(refused.is_err(), "{level}: append refuses the transaction");
    }
    assert_eq!(entries(&mut sql).await?.len(), WORKERS * APPENDS_PER_WORKER);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn correction_supersedes_and_the_original_stays_readable(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "supersede").await?;
    let mut app = store.database.application().await?;
    let decision = |value: &str| Entry {
        entry_type: "triage.decision",
        subject: "finding:CVE-2026-0002@pkg:pypi/requests@2.31.0",
        payload: Some(json!({"decision": value})),
        payload_digest: None,
        tool_versions: json!({}),
        actor: "user:analyst",
        supersedes: None,
    };

    let original = append(&mut app, &decision("not_affected")).await?;
    let before = entries(&mut app).await?;
    let correction = append(
        &mut app,
        &Entry {
            supersedes: Some(original),
            ..decision("affected")
        },
    )
    .await?;

    let stored = entries(&mut app).await?;
    assert_eq!(stored.len(), 2, "the correction is a new entry");
    assert_one_chain(&stored);
    assert_eq!(
        (stored[1].id, stored[1].supersedes),
        (correction, Some(original))
    );
    assert_eq!(
        stored[..1],
        before[..],
        "the original entry is unchanged and readable"
    );

    // A correction refers to an entry of the ledger.
    let unknown = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001);
    let dangling = append(
        &mut app,
        &Entry {
            supersedes: Some(unknown),
            ..decision("fixed")
        },
    )
    .await;
    assert!(
        dangling.is_err(),
        "an unknown superseded entry is refused: {dangling:?}"
    );
    assert_eq!(entries(&mut app).await?.len(), 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn append_refuses_an_entry_that_records_nothing_or_a_malformed_digest(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "refused").await?;
    let mut app = store.database.application().await?;
    let key_form = format!("sha256/{}", "ab".repeat(32));
    let upper_case = format!("sha256:{}", "AB".repeat(32));
    let by_digest = |digest| Entry {
        payload: None,
        payload_digest: digest,
        ..Entry::fact("artifact:registry.example/app", json!({}))
    };
    let fact = || Entry::fact("connection:1", json!({"name": "registry"}));
    let cases = [
        ("neither payload nor digest", by_digest(None)),
        (
            "the object key form of a digest",
            by_digest(Some(&key_form)),
        ),
        ("an upper-case digest", by_digest(Some(&upper_case))),
        (
            "an empty entry type",
            Entry {
                entry_type: "",
                ..fact()
            },
        ),
        ("an empty subject", Entry::fact("", json!({}))),
        (
            "an empty actor",
            Entry {
                actor: "",
                ..fact()
            },
        ),
    ];
    for (what, entry) in &cases {
        assert!(
            append(&mut app, entry).await.is_err(),
            "{what} must be refused"
        );
    }
    assert_eq!(entries(&mut app).await?, [], "no refused entry is stored");
    Ok(())
}
