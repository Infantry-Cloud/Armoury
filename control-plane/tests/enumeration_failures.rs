//! Story 2.2 enumeration failures (`test-db` step, served binary and a stub registry): a failure
//! shows its error, last success and next retry and keeps retrying with backoff; an edit starts a
//! fresh job, and a running attempt yields to it; a registry that echoes a secret leaks nothing.

use std::time::Duration;

use crate::blackbox::{
    TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, basic, body, job_waits, retry_wait, run_jobs_now},
    database::Store,
    registry_stub::{Auth, Fault, RegistryStub, digest},
    secret,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};

/// Enumeration jobs that are not finalised.
async fn open_jobs(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar(
        "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.enumerate' \
         AND finalized_at IS NULL",
    )
    .fetch_one(sql)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn an_unreachable_registry_shows_error_last_success_and_next_retry(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "unreachable").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    let ok = server.wait_for_status(&admin, &id, "ok")?;

    // The edit's test still reaches the registry; its enumeration does not.
    registry.fail_after(1, Fault::Unreachable);
    let response = server.json_call(&admin, "PUT", &format!("{CONNECTIONS}/{id}"), &saved)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "unreachable", "{failing}");
    assert!(
        !failing["last_error"]["message"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
    assert_eq!(
        failing["last_success_at"], ok["last_success_at"],
        "the last success stays"
    );
    assert_eq!(failing["images_found"], 1, "nothing is removed");
    let wait = retry_wait(&failing)?;
    assert!(
        (55..=65).contains(&wait),
        "the first retry waits 1 min: {wait} s"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn rejected_credentials_keep_retrying(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "rejected").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);
    // The save's test passes; then the registry refuses the credentials.
    registry.fail_after(1, Fault::Refused);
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

    let mut sql = store.sql().await?;
    let mut waits = Vec::new();
    for attempt in 1..=2 {
        let seen =
            crate::blackbox::becomes_true(crate::blackbox::connections::ENUMERATES_WITHIN, || {
                let connection = server.connection(&admin, &id)?;
                Ok(connection["status"] == "failing"
                    && retry_wait(&connection)
                        .is_ok_and(|wait| wait > 60 * i64::from(attempt - 1) + 5))
            })?;
        assert!(
            seen,
            "attempt {attempt} fails and shows its retry:\n{}",
            server.log()
        );
        let connection = server.connection(&admin, &id)?;
        assert_eq!(
            connection["last_error"]["code"], "unauthorized",
            "{connection}"
        );
        waits.push(retry_wait(&connection)?);
        assert!(
            job_waits(&mut sql, attempt).await?,
            "attempt {attempt}: the job waits for its retry, never discarded"
        );
        let drift: f64 = query_scalar(
            "SELECT abs(extract(epoch FROM j.scheduled_at - c.next_retry_at))::float8 \
             FROM river.river_job j, inventory.connections c \
             WHERE j.kind = 'inventory.enumerate' AND j.state = 'retryable' AND c.id = $1::uuid",
        )
        .bind(&id)
        .fetch_one(&mut sql)
        .await?;
        assert!(
            drift < 5.0,
            "the job runs when the connection says: {drift} s apart"
        );
        run_jobs_now(&mut sql).await?;
    }
    assert!(
        (55..=65).contains(&waits[0]) && (115..=125).contains(&waits[1]),
        "1 min, then 2 min: {waits:?}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn editing_a_failing_connection_starts_a_fresh_job(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "editfail").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);
    registry.fail_after(1, Fault::Refused);
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let id = server.create_connection(&admin, &saved)?;
    let mut sql = store.sql().await?;
    assert!(job_waits(&mut sql, 1).await?, "attempt 1 fails");
    run_jobs_now(&mut sql).await?;
    assert!(
        job_waits(&mut sql, 2).await?,
        "attempt 2 fails and waits 2 min"
    );

    // The edit's test passes, then its enumeration is refused again: the wait is back at 1 min.
    registry.fail_after(1, Fault::Refused);
    let path = format!("{CONNECTIONS}/{id}");
    let response = server.json_call(&admin, "PUT", &path, &saved)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        job_waits(&mut sql, 1).await?,
        "a fresh job fails its attempt 1"
    );
    let connection = server.connection(&admin, &id)?;
    let wait = retry_wait(&connection)?;
    assert!((55..=65).contains(&wait), "the first wait again: {wait} s");
    assert_eq!(open_jobs(&mut sql).await?, 1, "one job per connection");

    // A working registry: the edit runs at once, without waiting for the backoff.
    registry.recover();
    let response = server.json_call(&admin, "PUT", &path, &saved)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let ok = server.wait_for_status(&admin, &id, "ok")?;
    assert_eq!(ok["images_found"], 1, "{ok}");
    // The job completes a moment after its last write.
    let mut states: Vec<String> = Vec::new();
    for _ in 0..40 {
        states = query_scalar(
            "SELECT state::text FROM river.river_job WHERE kind = 'inventory.enumerate' ORDER BY id",
        )
        .fetch_all(&mut sql)
        .await?;
        if states.last().is_some_and(|state| state == "completed") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert_eq!(
        states,
        ["cancelled", "cancelled", "completed"],
        "each edit replaced the waiting job"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_edit_during_an_attempt_restarts_it_with_the_new_settings(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "editrun").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.empty_repositories((0..300).map(|index| format!("r{index:03}")));
    registry.repository("zz/app", &[("1", digest('a'))]);
    registry.slow_tags(Duration::from_millis(40));
    let id = server.create_connection(
        &admin,
        &body(&registry.url(), "anonymous", "catalog", &[], Value::Null),
    )?;
    // The attempt is under way once it has committed a step.
    let mut sql = store.sql().await?;
    let mut started = false;
    for _ in 0..240 {
        let progress: i64 = query_scalar("SELECT count(*) FROM inventory.enumeration_progress")
            .fetch_one(&mut sql)
            .await?;
        if progress > 0 {
            started = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        started,
        "the attempt records its first repository:\n{}",
        server.log()
    );

    let listed = body(
        &registry.url(),
        "anonymous",
        "repository_list",
        &["zz/app"],
        Value::Null,
    );
    let response = server.json_call(&admin, "PUT", &format!("{CONNECTIONS}/{id}"), &listed)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let edited = registry.requests().len();
    let ok = server.wait_for_status(&admin, &id, "ok")?;
    let after: Vec<String> = registry.requests()[edited..].to_vec();
    let old_reads = after
        .iter()
        .filter(|line| line.contains("/v2/r") && line.contains("/tags/list"))
        .count();
    // Image-less repositories commit about once a second (40 ms each), so the attempt stops
    // within about 25 reads; without the check it would read the 250 or so that are left.
    assert!(
        old_reads < 60,
        "the running attempt stops at its next commit: {old_reads} more old reads"
    );
    assert!(
        after
            .iter()
            .any(|line| line.contains("/v2/zz/app/tags/list")),
        "the new settings run: {after:?}"
    );
    assert_eq!(ok["discovery_mode"], "repository_list", "{ok}");
    let progress: i64 = query_scalar("SELECT count(*) FROM inventory.enumeration_progress")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(progress, 0, "no stale cursor is left");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_registry_that_echoes_a_secret_leaks_nothing(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "echo").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Basic, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    // The save's test passes; the enumeration's catalog then echoes the secret in a 500.
    registry.fail_after(1, Fault::Echo);
    let id = server.create_connection(&admin, &saved)?;
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "provider_error", "{failing}");
    let refused = server.json_call(&admin, "POST", CONNECTIONS, &saved)?;
    assert_eq!(refused.status, 422, "{}", refused.body);

    let header = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(format!("reader:{password}"))
    };
    // Any 12 characters of the password: a prefix left by a cut counts too.
    let pieces: Vec<&str> = (0..=password.len() - 12)
        .map(|at| &password[at..at + 12])
        .collect();
    let message = failing["last_error"]["message"]
        .as_str()
        .unwrap_or_default();
    for text in [message, refused.body.as_str()] {
        assert!(text.contains("[redacted]"), "the echo is redacted: {text}");
        for piece in pieces.iter().chain([&header.as_str()]) {
            assert!(!text.contains(piece), "{piece} in {text}");
        }
    }
    let stored: String =
        query_scalar("SELECT last_error_message FROM inventory.connections WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&mut store.sql().await?)
            .await?;
    assert_eq!(stored, message);
    let mut secrets: Vec<&str> = pieces.clone();
    secrets.push(&header);
    assert_log_holds_none(&server, &secrets, "an echoed secret");
    Ok(())
}
