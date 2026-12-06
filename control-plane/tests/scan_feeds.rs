//! Story 2.4 DB tests (`test-db` step, served binary, a fake Grype): a connected start fetches the
//! DB into its version folder and records it once, an air-gapped start without a DB reports it and
//! runs no Grype, a scan waits for a failed download to succeed, and a start enqueues one scan for
//! each stored SBOM without one.

mod blackbox;

use std::time::Duration;

use blackbox::{
    TestResult, becomes_true,
    database::Store,
    logged_line,
    scan::{
        DB_SOURCE, DB_VERSION, FakeGrype, fake_syft, open_scan_jobs, run_scan_jobs_now,
        scan_becomes, scan_job_becomes, served_with_sbom,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_connected_start_fetches_the_db_into_its_version_folder(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsfetch").await?;
    let grype = FakeGrype::new()?;
    let feeds = grype.folder.join("feeds");
    store.settings.serve_env.extend([
        (
            "ARMOURY_TEST_GRYPE",
            Some(grype.program().display().to_string()),
        ),
        ("ARMOURY_FEEDS_DIR", Some(feeds.display().to_string())),
    ]);
    let server = store.settings.serve()?;
    let database = feeds
        .join("grype")
        .join(DB_VERSION)
        .join("6/vulnerability.db");
    let fetched = becomes_true(Duration::from_secs(30), || Ok(database.is_file()))?;
    assert!(fetched, "no DB in its version folder:\n{}", server.log());
    assert_eq!(grype.calls(), ["db update", "db status -o json"]);
    let listing = || -> TestResult<Vec<String>> {
        Ok(std::fs::read_dir(feeds.join("grype"))?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect())
    };
    let only_version = becomes_true(Duration::from_secs(10), || Ok(listing()? == [DB_VERSION]))?;
    assert!(
        only_version,
        "only the activated folder stays: {:?}",
        listing()?
    );

    let mut sql = store.sql().await?;
    let row: (String, String, String) = query_as(
        "SELECT schema_version, built::text, source FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(DB_VERSION)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (row.0.as_str(), row.1.contains("2026-12-05 06:20:24")),
        ("v6.1.10", true)
    );
    assert_eq!(row.2, DB_SOURCE, "the listing URL with its checksum query");
    let entries: Vec<(String, Value)> = query_as(
        "SELECT subject, tool_versions FROM evidence.ledger \
         WHERE entry_type = 'feed.grype_db.activated'",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(
        entries,
        [(
            format!("grype_db:{DB_VERSION}"),
            json!({ "grype_db": DB_VERSION })
        )]
    );

    // A restart with the DB present fetches nothing and records nothing again.
    drop(server);
    let server = store.settings.serve()?;
    assert!(
        logged_line(&server, &["Grype DB present", DB_VERSION])?,
        "{}",
        server.log()
    );
    assert_eq!(grype.calls().len(), 2, "no second download");
    let count: i64 = query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = 'feed.grype_db.activated'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(count, 1, "one entry per version");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_air_gapped_start_without_a_db_reports_it_and_runs_no_grype(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "feedsairgap").await?;
    store.settings.air_gapped = true;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "no_database").await?,
        "{}",
        server.log()
    );
    let reason: String =
        query_scalar("SELECT failure_reason FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(reason, "no vulnerability database — import a feed bundle");
    assert!(logged_line(&server, &["WARN", "import a feed bundle"])?);
    let mut open = open_scan_jobs(&mut sql).await?;
    for _ in 0..120 {
        if open.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        open = open_scan_jobs(&mut sql).await?;
    }
    assert!(
        open.is_empty(),
        "the job completes; the bundle import enqueues again: {open:?}"
    );
    let findings: i64 = query_scalar("SELECT count(*) FROM scan.findings")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(findings, 0, "a gap, never zero findings of a scan");
    assert_eq!(grype.calls(), Vec::<String>::new(), "Grype never ran");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_start_enqueues_one_scan_for_an_sbom_without_one(superuser: PgPool) -> TestResult {
    // Connected, but the download fails: the scan reports the missing DB and snoozes.
    let mut store = Store::create(&superuser, "feedsbackfill").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    grype.fail_update()?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "no_database").await?,
        "{}",
        server.log()
    );
    let reason: String =
        query_scalar("SELECT failure_reason FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(&artifact)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        reason,
        "no vulnerability database yet — the download has not finished"
    );
    assert!(logged_line(
        &server,
        &["fetching the Grype DB failed", "unable to download"]
    )?);

    // As a Story 2.3 SBOM: stored, with neither a scan nor a job.
    drop(server);
    query("DELETE FROM river.river_job WHERE kind = 'scan.artifact'")
        .execute(&mut sql)
        .await?;
    query("DELETE FROM scan.scans").execute(&mut sql).await?;
    for enqueued in [r#""enqueued":1"#, r#""enqueued":0"#] {
        let server = store.settings.serve()?;
        assert!(
            logged_line(&server, &["scans enqueued", enqueued])?,
            "{}",
            server.log()
        );
        let jobs = open_scan_jobs(&mut sql).await?;
        assert_eq!(
            jobs.len(),
            1,
            "one job, unique while not finalised: {jobs:?}"
        );
        assert_eq!(jobs[0].0, artifact);
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_scan_waits_for_a_failed_download_to_succeed(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsretry").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    grype.fail_update()?;
    let (server, _registry, artifact) = served_with_sbom(&mut store, &grype, &syft, vec![]).await?;
    let mut sql = store.sql().await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "no_database").await?,
        "{}",
        server.log()
    );
    // Connected, the job snoozes: it stays open until the DB is present.
    assert!(
        scan_job_becomes(&mut sql, &artifact, "scheduled", None).await?,
        "{}",
        server.log()
    );

    // The fetch retries after its first backoff minute, without a restart.
    grype.allow_update()?;
    let database = server.feeds.join("grype").join(DB_VERSION);
    let fetched = becomes_true(Duration::from_secs(90), || Ok(database.is_dir()))?;
    assert!(fetched, "no DB after the retry:\n{}", server.log());
    run_scan_jobs_now(&mut sql).await?;
    assert!(
        scan_becomes(&mut sql, &artifact, "done").await?,
        "{}",
        server.log()
    );
    Ok(())
}
