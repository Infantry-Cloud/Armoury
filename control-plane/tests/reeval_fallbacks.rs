//! Story 4.2 DB tests of the matrix fallbacks (`test-db` step, served binary, a fake Grype): a
//! restart without the previous DB runs a full re-check, a failed diff records no run until it
//! succeeds, and a failed rescan is counted while an unindexed SBOM is always selected.

use std::time::{Duration, Instant};

use crate::blackbox::{
    Server, TestResult,
    database::Store,
    reeval::{
        DIFF, RUNS_WITHIN, V2, fleet, run_becomes, run_becomes_within, scan_db, selected, sorted,
        version,
    },
    scan::{DB_VERSION, FakeGrype},
};
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

/// A delta that names only A's source package.
const ONLY_A: &str = r#"{"schema": "anchore.io/schema/grype/db-diff/json/0.6.0/results", "databases": {}, "packages": [{"ecosystem": "deb", "name": "openssl"}]}"#;

/// Polls until the server log holds `text`; false after `RUNS_WITHIN`.
fn log_shows(server: &Server, text: &str) -> bool {
    let started = Instant::now();
    while started.elapsed() < RUNS_WITHIN {
        if server.log().contains(text) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

async fn has_run(sql: &mut PgConnection, version: &str) -> TestResult<bool> {
    Ok(
        query_scalar("SELECT EXISTS (SELECT 1 FROM reeval.runs WHERE version = $1)")
            .bind(version)
            .fetch_one(sql)
            .await?,
    )
}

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

#[sqlx::test(migrations = false)]
async fn without_a_previous_db_a_full_run_rechecks_every_scan(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevalfull").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    let c = fleet.ids[2].clone();
    unindex(&mut sql, &c).await?;
    // A Pod restart: the new process has an empty feeds folder and downloads only V2.
    drop(fleet.server);
    grype.diff(Some(DIFF))?;
    grype.listing.publish(V2.0, V2.1);
    let server = store.settings.serve()?;
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        server.log()
    );

    let run: (String, Option<String>, i32, Option<i32>, Option<String>) = query_as(
        "SELECT mode, previous_version, selected, not_reevaluated, diff_key FROM reeval.runs WHERE version = $1",
    )
    .bind(&v2)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(run, ("full".to_owned(), None, 3, Some(0), None));
    assert_eq!(
        selected(&mut sql, &v2).await?,
        sorted(fleet.ids.to_vec()),
        "every scan not on V2"
    );
    for id in &fleet.ids {
        assert_eq!(scan_db(&mut sql, id).await?, v2, "{id}");
    }
    assert!(
        !grype.calls().iter().any(|call| call.starts_with("db diff")),
        "no previous DB, so no diff"
    );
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
async fn a_failed_diff_records_no_run_until_it_succeeds(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "reevaldifffail").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let mut sql = store.sql().await?;
    let v2 = version(V2);
    grype.fail_diff(true)?;
    grype.listing.publish(V2.0, V2.1);
    assert!(
        log_shows(&fleet.server, "unable to diff the databases"),
        "{}",
        fleet.server.log()
    );
    assert!(!has_run(&mut sql, &v2).await?, "Grype exited 1: no run");

    grype.fail_diff(false)?;
    grype.diff(Some("not a diff"))?;
    assert!(
        log_shows(&fleet.server, "is not a diff document"),
        "{}",
        fleet.server.log()
    );
    assert!(!has_run(&mut sql, &v2).await?, "unreadable output: no run");
    for id in &fleet.ids {
        assert_eq!(
            scan_db(&mut sql, id).await?,
            DB_VERSION,
            "nothing rescanned"
        );
    }

    grype.diff(Some(DIFF))?;
    // Two failed starts: the next one waits a backoff of 120 s.
    assert!(
        run_becomes_within(&mut sql, &v2, "evaluated", Duration::from_secs(300)).await?,
        "{}",
        fleet.server.log()
    );
    let mode: String = query_scalar("SELECT mode FROM reeval.runs WHERE version = $1")
        .bind(&v2)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(mode, "delta", "the next tick tries the diff again");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_rescan_is_counted_and_an_unindexed_sbom_is_selected(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "reevalrescanfail").await?;
    let grype = FakeGrype::new()?;
    let fleet = fleet(&mut store, &grype, [false, true, false]).await?;
    let [a, b, c] = &fleet.ids;
    let mut sql = store.sql().await?;
    // C's SBOM was indexed before Story 4.2; the delta names only A.
    unindex(&mut sql, c).await?;
    grype.diff(Some(ONLY_A))?;
    grype.fail(Some("[0001] ERROR the scan broke"))?;
    grype.listing.publish(V2.0, V2.1);
    let v2 = version(V2);
    assert!(
        run_becomes(&mut sql, &v2, "evaluated").await?,
        "{}",
        fleet.server.log()
    );

    assert_eq!(
        selected(&mut sql, &v2).await?,
        sorted(vec![a.clone(), c.clone()]),
        "an unindexed SBOM is always selected"
    );
    let not_reevaluated: Option<i32> =
        query_scalar("SELECT not_reevaluated FROM reeval.runs WHERE version = $1")
            .bind(&v2)
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(not_reevaluated, Some(2), "both rescans failed");
    for id in [a, c] {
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
    assert_eq!(
        effective(&mut sql, b).await?,
        v2,
        "unaffected B reads the run"
    );
    Ok(())
}
