//! Story 2.4 and 4.1 DB tests (`test-db` step, served binary, a fake Grype and DB listing): a
//! connected start downloads the DB into its version folder and records it once, an air-gapped
//! start without a DB reports it and requests nothing, a scan waits for a failed download to
//! succeed, and a start enqueues one scan for each stored SBOM without one.

use std::time::Duration;

use crate::blackbox::{
    TestResult, becomes_true,
    database::Store,
    logged_line,
    scan::{
        DB_BUILT, DB_SCHEMA, DB_VERSION, FakeGrype, fake_syft, open_scan_jobs, run_scan_jobs_now,
        scan_becomes, scan_job_becomes, served_with_sbom,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, query, query_as, query_scalar};

#[sqlx::test(migrations = false)]
async fn a_connected_start_fetches_the_db_into_its_version_folder(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedsfetch").await?;
    let grype = FakeGrype::new()?;
    let checksum = grype.listing.publish(DB_SCHEMA, DB_BUILT);
    let feeds = grype.folder.join("feeds");
    store.settings.serve_env.extend(grype.env());
    store
        .settings
        .serve_env
        .push(("ARMOURY_FEEDS_DIR", Some(feeds.display().to_string())));
    let server = store.settings.serve()?;
    let database = feeds
        .join("grype")
        .join(DB_VERSION)
        .join("6/vulnerability.db");
    let fetched = becomes_true(Duration::from_secs(30), || Ok(database.is_file()))?;
    assert!(fetched, "no DB in its version folder:\n{}", server.log());
    let calls = grype.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[0].starts_with("db import /") && calls[0].ends_with("/db.tar.zst"),
        "Grype imports the downloaded archive: {calls:?}"
    );
    assert_eq!(calls[1], "db status -o json");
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
    let row: (String, String, String, Option<String>, bool) = query_as(
        "SELECT schema_version, built::text, source, checksum, retrieved_at IS NOT NULL \
         FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(DB_VERSION)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        (row.0.as_str(), row.1.contains("2026-12-05 06:20:24")),
        (DB_SCHEMA, true)
    );
    assert_eq!(
        row.2,
        grype.listing.archive_url(DB_SCHEMA, DB_BUILT),
        "the archive URL"
    );
    assert_eq!(row.3.as_deref(), Some(checksum.as_str()));
    assert!(row.4, "the retrieval time is recorded");
    let entries: Vec<(String, Value, Value)> = query_as(
        "SELECT subject, tool_versions, payload FROM evidence.ledger \
         WHERE entry_type = 'feed.grype_db.activated'",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    let (subject, tools, payload) = &entries[0];
    assert_eq!(subject, &format!("grype_db:{DB_VERSION}"));
    assert_eq!(tools, &json!({ "grype_db": DB_VERSION }));
    assert_eq!(payload["checksum"], json!(checksum));
    assert_eq!(payload["source"], json!(row.2));
    assert!(payload["retrieved_at"].is_string(), "{payload}");

    // A restart with the DB present reads the listing, downloads nothing and records nothing again.
    drop(server);
    let server = store.settings.serve()?;
    assert!(
        logged_line(&server, &["Grype DB present", DB_VERSION])?,
        "{}",
        server.log()
    );
    assert!(
        logged_line(&server, &["Grype DB is current", DB_VERSION])?,
        "{}",
        server.log()
    );
    assert_eq!(grype.calls().len(), 2, "no second import");
    assert_eq!(grype.listing.downloads(), 1, "no second download");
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
    assert_eq!(
        grype.listing.requests(),
        Vec::<String>::new(),
        "no request reaches the listing"
    );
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
        &["updating the Grype DB failed", "503 Service Unavailable"]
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

    // The update retries after its first backoff minute, without a restart.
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
