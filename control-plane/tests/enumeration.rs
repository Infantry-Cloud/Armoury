//! Story 2.2 enumeration tests (`test-db` step, served binary and a stub registry): the job and its
//! save share a transaction, digests become artifacts with ledger entries, a stopped enumeration
//! resumes at its cursor, and repository lists read their prefixes and report missing names.
//! Failures and edits are in `enumeration_failures.rs`.

mod blackbox;

use blackbox::{
    TestResult,
    connections::{CONNECTIONS, basic, body, run_jobs_now},
    database::Store,
    registry_stub::{Auth, Fault, RegistryStub, digest},
    secret,
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, query, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn save_enqueues_in_the_same_transaction(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "enqueue").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);

    // When the job cannot be queued, the connection, its credential and its entry roll back too.
    let mut sql = store.sql().await?;
    let app = &store.database.app;
    let revoke = format!(r#"REVOKE INSERT ON river.river_job FROM "{app}""#);
    let restore = format!(r#"GRANT INSERT ON river.river_job TO "{app}""#);
    query(AssertSqlSafe(revoke)).execute(&mut sql).await?;
    let refused = server.json_call(&admin, "POST", CONNECTIONS, &saved)?;
    query(AssertSqlSafe(restore)).execute(&mut sql).await?;
    assert_eq!(refused.status, 500, "{}", refused.body);
    // The leader's re-enumeration at start is not the save's job.
    for (table, only) in [
        ("inventory.connections", "true"),
        ("inventory.connection_credentials", "true"),
        ("river.river_job", "kind <> 'inventory.reenumerate'"),
    ] {
        let rows: i64 = query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE {only}"
        )))
        .fetch_one(&mut sql)
        .await?;
        assert_eq!(rows, 0, "{table} after a save whose job failed");
    }
    let entries: i64 =
        query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type LIKE 'connection.%'")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        entries, 0,
        "no connection entry after a save whose job failed"
    );

    let id = server.create_connection(&admin, &saved)?;
    let jobs: Vec<(String, String, i16, Value)> = query_as(
        "SELECT kind, queue, max_attempts, args FROM river.river_job \
             WHERE kind = 'inventory.enumerate' ORDER BY id",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    let (kind, queue, max_attempts, args) = &jobs[0];
    assert_eq!(
        (kind.as_str(), queue.as_str(), *max_attempts),
        ("inventory.enumerate", "inventory", i16::MAX)
    );
    assert_eq!(args["connection_id"], id.as_str());
    let created: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'connection.created' AND subject = 'connection:' || $1",
    )
    .bind(&id)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(created, 1, "one connection.created entry");
    server.wait_for_status(&admin, &id, "ok")?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn digests_become_artifacts_with_one_ledger_entry_each(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "artifacts").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository(
        "team/app",
        &[
            ("1", digest('a')),
            ("latest", digest('a')),
            ("2", digest('b')),
        ],
    );

    let id = server.create_connection(
        &admin,
        &body(
            &registry.url(),
            "basic",
            "catalog",
            &[],
            basic("reader", &password),
        ),
    )?;
    let connection = server.wait_for_status(&admin, &id, "ok")?;
    assert_eq!(connection["images_found"], 2);
    assert!(connection["last_success_at"].is_string(), "{connection}");

    let mut sql = store.sql().await?;
    let artifacts: Vec<(String, String, Vec<String>, String)> = query_as(
        "SELECT id::text, digest, tags, artifact_type FROM inventory.artifacts ORDER BY digest",
    )
    .fetch_all(&mut sql)
    .await?;
    let shape: Vec<(&str, Vec<&str>)> = artifacts
        .iter()
        .map(|(_, digest, tags, _)| (digest.as_str(), tags.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(
        shape,
        [
            (digest('a').as_str(), vec!["1", "latest"]),
            (digest('b').as_str(), vec!["2"])
        ]
    );
    for (id, _, _, artifact_type) in &artifacts {
        assert_eq!(id.as_bytes()[14], b'7', "a UUIDv7: {id}");
        assert_eq!(artifact_type, "image");
    }
    let entries: Vec<String> = query_scalar(
        "SELECT subject FROM evidence.ledger WHERE entry_type = 'artifact.discovered' ORDER BY seq",
    )
    .fetch_all(&mut sql)
    .await?;
    let mut expected: Vec<String> = artifacts
        .iter()
        .map(|(id, ..)| format!("artifact:{id}"))
        .collect();
    let mut sorted = entries.clone();
    sorted.sort();
    expected.sort();
    assert_eq!(sorted, expected, "one entry per artifact");

    // A second enumeration finds the same digests, one with a new tag: the tag is stored, and
    // there is no new artifact and no new entry.
    registry.repository(
        "team/app",
        &[
            ("1", digest('a')),
            ("latest", digest('a')),
            ("stable", digest('a')),
            ("2", digest('b')),
        ],
    );
    let response = server.json_call(
        &admin,
        "PUT",
        &format!("{CONNECTIONS}/{id}"),
        &body(&registry.url(), "basic", "catalog", &[], Value::Null),
    )?;
    assert_eq!(response.status, 200, "{}", response.body);
    server.wait_for_status(&admin, &id, "ok")?;
    let again: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'artifact.discovered'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(again, 2);
    let tags: Vec<String> = query_scalar("SELECT tags FROM inventory.artifacts WHERE digest = $1")
        .bind(digest('a'))
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(tags, ["1", "latest", "stable"]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_stopped_enumeration_resumes_at_its_cursor(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "resume").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    // Three catalog pages of 100; the image is on the third.
    registry.empty_repositories((0..250).map(|index| format!("r{index:03}")));
    registry.repository("zz/app", &[("1", digest('a'))]);
    // The test reads one page, the job two; the third page does not answer.
    registry.fail_after(3, Fault::Unreachable);

    let id = server.create_connection(
        &admin,
        &body(&registry.url(), "anonymous", "catalog", &[], Value::Null),
    )?;
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "unreachable", "{failing}");
    let mut sql = store.sql().await?;
    let cursor: String = query_scalar(
        "SELECT cursor FROM inventory.enumeration_progress WHERE connection_id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(&mut sql)
    .await?;
    assert!(
        cursor.contains("last=r199"),
        "the cursor keeps page 2's next link: {cursor}"
    );

    registry.recover();
    let before = registry.requests().len();
    run_jobs_now(&mut sql).await?;
    let done = server.wait_for_status(&admin, &id, "ok")?;
    assert_eq!(done["images_found"], 1);
    let resumed = registry.requests()[before..]
        .iter()
        .find(|line| line.contains("/v2/_catalog"))
        .cloned()
        .unwrap_or_default();
    assert!(
        resumed.contains("last=r199"),
        "the job resumes after page 2: {resumed}"
    );
    let progress: i64 = query_scalar("SELECT count(*) FROM inventory.enumeration_progress")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(progress, 0, "a finished enumeration clears its cursor");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_prefix_of_many_pages_stops_at_its_end(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "prefix").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    // Two catalog pages under the prefix, then names past it.
    registry.empty_repositories((0..150).map(|index| format!("team/r{index:03}")));
    registry.repository("team/zz", &[("1", digest('a'))]);
    registry.empty_repositories((0..150).map(|index| format!("zz/r{index:03}")));

    let id = server.create_connection(
        &admin,
        &body(
            &registry.url(),
            "anonymous",
            "repository_list",
            &["team/"],
            Value::Null,
        ),
    )?;
    let done = server.wait_for_status(&admin, &id, "ok")?;
    assert_eq!(done["images_found"], 1, "{done}");
    let past: Vec<String> = registry
        .requests()
        .into_iter()
        .filter(|line| line.contains("/v2/_catalog") && line.contains("last=zz"))
        .collect();
    assert_eq!(
        past,
        Vec::<String>::new(),
        "no page past the prefix is read"
    );
    assert!(
        !registry
            .requests()
            .iter()
            .any(|line| line.contains("/v2/zz/")),
        "no repository past the prefix is read"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_missing_listed_repository_is_reported_after_the_others(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "missing").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    registry.repository("team/web", &[("1", digest('b'))]);
    // `team/refused` answers 401, as GHCR does for a name it does not have.
    let listed = ["team/app", "team/gone", "team/refused", "team/web"];
    let id = server.create_connection(
        &admin,
        &body(
            &registry.url(),
            "anonymous",
            "repository_list",
            &listed,
            Value::Null,
        ),
    )?;
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "not_found", "{failing}");
    let message = failing["last_error"]["message"]
        .as_str()
        .unwrap_or_default();
    assert!(
        message.contains("team/gone") && message.contains("team/refused"),
        "{message}"
    );
    assert_eq!(failing["images_found"], 2, "the names after it are read");
    assert!(failing["last_success_at"].is_null(), "{failing}");
    let wait = blackbox::connections::retry_wait(&failing)?;
    assert!((55..=65).contains(&wait), "the normal backoff: {wait} s");
    let mut sql = store.sql().await?;
    let progress: i64 = query_scalar("SELECT count(*) FROM inventory.enumeration_progress")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(progress, 0, "the retry reads the list from its start");
    Ok(())
}
