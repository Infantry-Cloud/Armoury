//! Story 4.15 DB tests (`test-db` step, served binary, a fake Grype): a restart without the previous DB
//! gives the same run as without the restart (AC 2), a start that fails records no run and is tried again,
//! and a run waits while a failed rescan of its selection retries, up to its third failure (DW-180).

use std::time::Duration;

use crate::blackbox::{
    TestResult,
    database::Store,
    findings::get,
    reeval::{V2, fleet, full_run, run_becomes, run_row, scan_db, selected, sorted, version},
    scan::{DB_VERSION, FakeGrype, SCANS_WITHIN, run_scan_jobs_now, scan_job_becomes},
};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_scalar};

/// Longer than the 30 s tick that finishes a run, shorter than the first retry's 1 min.
const PAST_A_TICK: Duration = Duration::from_secs(35);

async fn unindex(sql: &mut PgConnection, id: &str) -> TestResult {
    query("DELETE FROM inventory.sbom_match_keys WHERE artifact_id = $1::uuid")
        .bind(id)
        .execute(sql)
        .await?;
    Ok(())
}

async fn effective(sql: &mut PgConnection, id: &str) -> TestResult<String> {
    Ok(
        query_scalar("SELECT db_version FROM scan.evaluations WHERE artifact_id = $1::uuid")
            .bind(id)
            .fetch_one(sql)
            .await?,
    )
}

/// The run's outcome; None while it waits.
async fn outcome(sql: &mut PgConnection, version: &str) -> TestResult<Option<String>> {
    Ok(
        query_scalar("SELECT outcome FROM reeval.runs WHERE version = $1")
            .bind(version)
            .fetch_one(sql)
            .await?,
    )
}

/// Every rescan has failed `failures` times and waits for its next attempt.
async fn all_failed(sql: &mut PgConnection, ids: &[String], failures: i16) -> TestResult<bool> {
    for id in ids {
        if !scan_job_becomes(&mut *sql, id, "retryable", Some(failures)).await? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[sqlx::test(migrations = false)]
async fn after_a_restart_the_next_db_rechecks_every_scan(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalrestart").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    let c = fleet.ids[2].clone();
    unindex(&mut sql, &c).await?;
    // A Pod restart: the new process has an empty feeds folder and downloads only V2.
    drop(fleet.server);
    grype.listing.publish(V2.0, V2.1);
    let server = store.settings.serve()?;
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        server.log()
    );

    assert!(!server.feeds.join("grype").join(DB_VERSION).exists());
    assert_eq!(
        run_row(&mut sql, &v2).await?,
        full_run(),
        "the same run as without the restart (`reeval_runs.rs`)"
    );
    assert_eq!(
        selected(&mut sql, &v2).await?,
        sorted(fleet.ids.to_vec()),
        "every scan not on V2"
    );
    for id in &fleet.ids {
        assert_eq!(scan_db(&mut sql, id).await?, v2, "{id}");
    }
    let indexed: i64 =
        query_scalar("SELECT count(*) FROM inventory.sbom_match_keys WHERE artifact_id = $1::uuid")
            .bind(&c)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        indexed, 1,
        "the start's backfill indexes C again from its stored SBOM"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_start_records_no_run_until_it_succeeds(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalstart").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    // The run row is written before its jobs: without them it must roll back.
    let app = &store.database.app;
    let revoke = format!(r#"REVOKE INSERT ON river.river_job FROM "{app}""#);
    let restore = format!(r#"GRANT INSERT ON river.river_job TO "{app}""#);
    query(AssertSqlSafe(revoke)).execute(&mut sql).await?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    let started = std::time::Instant::now();
    while !fleet
        .server
        .log()
        .contains("starting a re-evaluation failed")
    {
        assert!(started.elapsed() < SCANS_WITHIN, "{}", fleet.server.log());
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let runs: i64 = query_scalar("SELECT count(*) FROM reeval.runs WHERE version = $1")
        .bind(&v2)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(runs, 0, "nothing is recorded on a failure");

    query(AssertSqlSafe(restore)).execute(&mut sql).await?;
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(run_row(&mut sql, &v2).await?, full_run());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_run_waits_for_the_retry_of_a_failed_rescan(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalretry").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    grype.fail(Some("[0001] ERROR the scan broke"))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "waiting").await?,
        "{}",
        fleet.server.log()
    );
    assert!(
        all_failed(&mut sql, &fleet.ids, 1).await?,
        "{}",
        fleet.server.log()
    );
    tokio::time::sleep(PAST_A_TICK).await;
    let waiting = outcome(&mut sql, &v2).await?;
    assert_eq!(waiting, None, "the run waits for the retries");
    let auditor = store.session_for("auditor").await?;
    let posture = get(&fleet.server, "/api/v1/posture", &auditor)?;
    assert_eq!(
        (
            &posture["checking"]["active"],
            &posture["checking"]["reevaluating"]
        ),
        (&json!(true), &json!(3)),
        "{posture}"
    );

    grype.fail(None)?;
    run_scan_jobs_now(&mut sql).await?;
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(run_row(&mut sql, &v2).await?, full_run());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_rescan_that_fails_three_times_is_counted(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalrescanfail").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    grype.fail(Some("[0001] ERROR the scan broke"))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "waiting").await?,
        "{}",
        fleet.server.log()
    );
    for failures in 1..=3 {
        assert!(
            all_failed(&mut sql, &fleet.ids, failures).await?,
            "failure {failures}: {}",
            fleet.server.log()
        );
        if failures == 2 {
            tokio::time::sleep(PAST_A_TICK).await;
            let waiting = outcome(&mut sql, &v2).await?;
            assert_eq!(waiting, None, "two failures do not end the wait");
        }
        if failures < 3 {
            run_scan_jobs_now(&mut sql).await?;
        }
    }
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );
    assert_eq!(
        run_row(&mut sql, &v2).await?.3,
        Some(3),
        "each rescan failed"
    );
    for id in &fleet.ids {
        assert_eq!(
            scan_db(&mut sql, id).await?,
            DB_VERSION,
            "{id} keeps its scan"
        );
        assert_eq!(
            effective(&mut sql, id).await?,
            DB_VERSION,
            "{id} shows its old DB, not the run's"
        );
    }
    Ok(())
}
