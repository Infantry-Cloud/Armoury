//! Story 2.4 scan failures (`test-db` step, served binary, a fake Syft and a fake Grype): a failure
//! marks the artifact `scan_failed` with a steady reason and retries with backoff, a later success
//! clears it, and a failure or a missing DB after that keeps the `done` scan.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    scan::{
        DB_VERSION, FakeGrype, SCAN_OUTPUT, completed, fake_syft, rescan, run_scan_jobs_now,
        scan_becomes, scan_job_becomes, served_with_sbom,
    },
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_failing_grype_marks_scan_failed_and_keeps_a_done_scan(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "scanfail").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let stderr = format!(
        "{}\n[0001] ERROR failed to load vulnerability db\n",
        "x".repeat(700)
    );
    grype.fail(Some(&stderr))?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "scan_failed").await?,
        "{}",
        server.log()
    );
    let reason = failure_reason(&mut sql, &artifact)
        .await?
        .unwrap_or_default();
    assert!(
        reason.starts_with("Grype exited with status 1: "),
        "{reason}"
    );
    assert!(
        reason.ends_with("ERROR failed to load vulnerability db\n") && !reason.contains("[0001]"),
        "{reason}"
    );
    let tail = reason.trim_start_matches("Grype exited with status 1: ");
    assert!(
        tail.len() <= 500,
        "the stderr tail is at most 500 bytes: {}",
        tail.len()
    );
    assert_eq!(completed(&mut sql).await?, 0, "no entry without a scan");
    assert!(
        scan_job_becomes(&mut sql, &artifact, "retryable", Some(1)).await?,
        "{}",
        server.log()
    );
    let wait: f64 = query_scalar(
        "SELECT extract(epoch FROM scheduled_at - attempted_at)::float8 FROM river.river_job \
         WHERE kind = 'scan.artifact' AND state = 'retryable' AND attempt = 1",
    )
    .fetch_one(&mut sql)
    .await?;
    assert!((55.0..=65.0).contains(&wait), "retries after 1 min: {wait}");

    // The same failure again writes no history version and keeps when it first showed.
    let first_failed_at = failed_at(&mut sql, &artifact).await?;
    run_scan_jobs_now(&mut sql).await?;
    assert!(
        scan_job_becomes(&mut sql, &artifact, "retryable", Some(2)).await?,
        "{}",
        server.log()
    );
    assert_eq!(failed_at(&mut sql, &artifact).await?, first_failed_at);
    let history: i64 =
        query_scalar("SELECT count(*) FROM scan.scans_history WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(history, 0, "an unchanged failure writes no history");

    // A later success clears the reason; a failure after it keeps the `done` scan.
    grype.fail(None)?;
    run_scan_jobs_now(&mut sql).await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    assert_eq!(failure_reason(&mut sql, &artifact).await?, None);
    grype.fail(Some("[0000] ERROR broken\n"))?;
    rescan(&mut sql, &artifact).await?;
    assert!(
        scan_job_becomes(&mut sql, &artifact, "retryable", Some(1)).await?,
        "{}",
        server.log()
    );
    assert_eq!(
        status(&mut sql, &artifact).await?,
        ("done".to_owned(), None)
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_output_of_another_db_marks_scan_failed(superuser: PgPool) -> TestResult {
    let mut output: Value = serde_json::from_str(SCAN_OUTPUT)?;
    output["descriptor"]["db"]["status"]["built"] = json!("2026-12-07T06:20:24Z");
    let mut store = Store::create(&superuser, "scanotherdb").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    grype.output(&serde_json::to_string(&output)?)?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "scan_failed").await?,
        "{}",
        server.log()
    );
    assert_eq!(
        failure_reason(&mut sql, &artifact).await?,
        Some(format!(
            "Grype used the DB v6.1.10_2026-12-07T06:20:24Z, not the current {DB_VERSION}"
        ))
    );
    assert_eq!(
        completed(&mut sql).await?,
        0,
        "no entry for a refused output"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_missing_db_after_a_done_scan_keeps_it(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "scannodb").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    std::fs::remove_dir_all(server.feeds.join("grype").join(DB_VERSION))?;
    rescan(&mut sql, &artifact).await?;
    // Connected, the job snoozes until a DB is present.
    assert!(
        scan_job_becomes(&mut sql, &artifact, "scheduled", None).await?,
        "{}",
        server.log()
    );
    assert_eq!(
        status(&mut sql, &artifact).await?,
        ("done".to_owned(), None)
    );
    assert_eq!(
        grype.scan_env().len(),
        1,
        "Grype ran only for the first scan"
    );
    Ok(())
}

async fn failure_reason(sql: &mut PgConnection, artifact: &str) -> TestResult<Option<String>> {
    Ok(
        query_scalar("SELECT failure_reason FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?,
    )
}

async fn failed_at(sql: &mut PgConnection, artifact: &str) -> TestResult<Option<String>> {
    Ok(
        query_scalar("SELECT failed_at::text FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?,
    )
}

async fn status(sql: &mut PgConnection, artifact: &str) -> TestResult<(String, Option<String>)> {
    Ok(
        query_as("SELECT status, failure_reason FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?,
    )
}
