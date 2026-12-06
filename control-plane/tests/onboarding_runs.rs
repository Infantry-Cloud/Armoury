//! Story 2.5 enumeration runs (`test-db` step, served binary, a stub registry): a run keeps its
//! visits across attempts, a cursor without a run restarts, a `Missing` run marks nothing, a tick
//! keeps a waiting job's backoff, the leader's start runs a tick, and a zero interval refuses.

mod blackbox;

use std::time::{Duration, Instant};

use blackbox::{
    Settings, TestResult,
    connections::{body, job_waits, run_jobs_now},
    database::Store,
    onboarding::{
        NOTICED_WITHIN, artifact_appears, completed_jobs, entries, every_two_seconds, is_removed,
        more_reenumerations,
    },
    registry_stub::{Fault, RegistryStub, digest},
    s3_stub::S3Stub,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

/// Polls until the leader's start tick has completed; false after `NOTICED_WITHIN`.
async fn reenumerated_at_start(sql: &mut PgConnection) -> TestResult<bool> {
    let started = Instant::now();
    while started.elapsed() < NOTICED_WITHIN {
        if completed_jobs(&mut *sql, "inventory.reenumerate").await? > 0 {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// A stub whose `aaa/app` sorts onto catalog page 1, before 150 empty names on two pages.
fn two_pages() -> std::io::Result<RegistryStub> {
    let registry = RegistryStub::anonymous()?;
    registry.repository("aaa/app", &[("1", digest('a'))]);
    registry.empty_repositories((0..150).map(|n| format!("empty/{n:03}")));
    Ok(registry)
}

#[sqlx::test(migrations = false)]
async fn visits_of_an_earlier_attempt_count_at_the_runs_end(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "visits").await?;
    store.settings.serve_env.extend(every_two_seconds());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = two_pages()?;
    // The save's connection test reads one page, the run page 1, and page 2 fails.
    registry.fail_after(2, Fault::Unreachable);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    let mut sql = store.sql().await?;
    assert!(job_waits(&mut sql, 1).await?, "{}", server.log());
    let artifact = artifact_appears(&mut sql, &digest('a')).await?;
    let runs: i64 = query_scalar(
        "SELECT count(*) FROM inventory.enumeration_progress WHERE connection_id = $1::uuid \
         AND run IS NOT NULL",
    )
    .bind(&id)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(runs, 1, "the attempt failed after page 1 was recorded");

    // The next attempt reads page 2 only; the visit of page 1 keeps `aaa/app` present.
    registry.recover();
    run_jobs_now(&mut sql).await?;
    server.wait_for_status(&admin, &id, "ok")?;
    assert!(!is_removed(&mut sql, &artifact).await?, "{}", server.log());
    assert_eq!(entries(&mut sql, "artifact.removed", &artifact).await?, 0);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_cursor_without_a_run_restarts_from_the_first_page(superuser: PgPool) -> TestResult {
    // The default interval: after the start tick, only this test makes a run happen.
    let mut store = Store::create(&superuser, "norun").await?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_REENUMERATE_INTERVAL", None));
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let mut sql = store.sql().await?;
    assert!(reenumerated_at_start(&mut sql).await?, "{}", server.log());
    let registry = two_pages()?;
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let artifact = artifact_appears(&mut sql, &digest('a')).await?;

    // A page-2 cursor as stored before runs existed, then the connection's job runs again.
    query(
        "INSERT INTO inventory.enumeration_progress (connection_id, cursor) VALUES ($1::uuid, $2)",
    )
    .bind(&id)
    .bind(r#"{"after":"/v2/_catalog?last=empty/098&n=100"}"#)
    .execute(&mut sql)
    .await?;
    let seen = registry.requests().len();
    let job: i64 = query_scalar(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now(), \
         finalized_at = NULL, attempt = 0 WHERE id = (SELECT max(id) FROM river.river_job \
         WHERE kind = 'inventory.enumerate' AND args->>'connection_id' = $1) RETURNING id",
    )
    .bind(&id)
    .fetch_one(&mut sql)
    .await?;
    let started = Instant::now();
    loop {
        let state: String = query_scalar("SELECT state::text FROM river.river_job WHERE id = $1")
            .bind(job)
            .fetch_one(&mut sql)
            .await?;
        if state == "completed" {
            break;
        }
        assert!(
            started.elapsed() < NOTICED_WITHIN,
            "{state}\n{}",
            server.log()
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    assert!(!is_removed(&mut sql, &artifact).await?, "{}", server.log());
    assert_eq!(entries(&mut sql, "artifact.removed", &artifact).await?, 0);
    let requests = registry.requests();
    let catalog = requests[seen..]
        .iter()
        .find(|request| request.contains("/v2/_catalog"))
        .ok_or("no catalog request")?;
    assert!(!catalog.contains("last="), "page 1 first: {catalog}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_run_that_ends_missing_marks_nothing(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "missing").await?;
    store.settings.serve_env.extend(every_two_seconds());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    registry.repository("team/old", &[("1", digest('b'))]);
    let listed = ["team/app", "team/old"];
    let saved = body(
        &registry.url(),
        "anonymous",
        "repository_list",
        &listed,
        Value::Null,
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let old = artifact_appears(&mut sql, &digest('b')).await?;

    registry.remove_repository("team/old");
    let failing = server.wait_for_status(&admin, &id, "failing")?;
    assert_eq!(failing["last_error"]["code"], "not_found", "{failing}");
    assert!(!is_removed(&mut sql, &old).await?, "{}", server.log());
    assert_eq!(entries(&mut sql, "artifact.removed", &old).await?, 0);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_tick_keeps_a_waiting_jobs_backoff(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "backoff").await?;
    store.settings.serve_env.extend(every_two_seconds());
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    // The save's connection test reads one page; the run's first page fails.
    registry.fail_after(1, Fault::Unreachable);
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let id = server.create_connection(&admin, &saved)?;
    let mut sql = store.sql().await?;
    assert!(job_waits(&mut sql, 1).await?, "{}", server.log());
    let open = "SELECT id, attempt, scheduled_at::text FROM river.river_job \
         WHERE kind = 'inventory.enumerate' AND args->>'connection_id' = $1 \
         AND state NOT IN ('completed', 'cancelled', 'discarded')";
    let waiting: Vec<(i64, i16, String)> = query_as(open).bind(&id).fetch_all(&mut sql).await?;
    assert_eq!(waiting.len(), 1, "{waiting:?}");

    more_reenumerations(&mut sql, 2).await?;
    let after: Vec<(i64, i16, String)> = query_as(open).bind(&id).fetch_all(&mut sql).await?;
    assert_eq!(after, waiting, "the ticks skip the waiting job");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_leaders_start_runs_a_reenumeration(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "onstart").await?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_REENUMERATE_INTERVAL", None));
    let server = store.settings.serve()?;
    let mut sql = store.sql().await?;
    assert!(
        reenumerated_at_start(&mut sql).await?,
        "no tick before the 15 min interval:\n{}",
        server.log()
    );
    Ok(())
}

#[test]
fn a_zero_interval_refuses_to_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    let mut settings = Settings::without_database(&object_store.endpoint())?;
    settings
        .serve_env
        .push(("ARMOURY_REENUMERATE_INTERVAL", Some("0".to_owned())));
    let run = settings.serve_to_exit(Duration::from_secs(20))?;
    assert_ne!(run.code, Some(0), "{}", run.output);
    assert!(
        run.output.contains("ARMOURY_REENUMERATE_INTERVAL"),
        "the message names the variable:\n{}",
        run.output
    );
    Ok(())
}
