//! Story 2.5 backlog tests (`test-db` step, a migrated database, River rows written by SQL):
//! `scan.backlog()` counts the jobs per stage and estimates completion, as the application login.

mod blackbox;

use blackbox::{TestResult, database::Store};
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

/// stage, queued, running, failed, completed recently, estimate and pipeline estimate in seconds.
type Row = (String, i64, i64, i64, i64, Option<f64>, Option<f64>);

async fn backlog(app: &mut PgConnection) -> TestResult<Vec<Row>> {
    Ok(query_as(
        "SELECT stage, queued, running, failed, completed_recently, \
         extract(epoch FROM estimate)::float8, extract(epoch FROM pipeline_estimate)::float8 \
         FROM scan.backlog()",
    )
    .fetch_all(app)
    .await?)
}

/// `count` River jobs of `kind` in `state`, attempted and finalised the given minutes ago.
async fn jobs(
    sql: &mut PgConnection,
    kind: &str,
    state: &str,
    count: i32,
    attempted: Option<i32>,
    finalized: Option<i32>,
) -> TestResult {
    query(
        "INSERT INTO river.river_job (args, kind, max_attempts, queue, state, attempt, \
         attempted_at, finalized_at) SELECT '{}', $1, 25, 'test', $2::river.river_job_state, \
         CASE WHEN $4::int4 IS NULL THEN 0 ELSE 1 END, \
         now() - make_interval(mins => $4::int4), now() - make_interval(mins => $5::int4) \
         FROM generate_series(1, $3)",
    )
    .bind(kind)
    .bind(state)
    .bind(count)
    .bind(attempted)
    .bind(finalized)
    .execute(sql)
    .await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_idle_pipeline_has_zero_backlog(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "idle").await?;
    let mut app = store.database.application().await?;
    let zero = Some(0.0);
    assert_eq!(
        backlog(&mut app).await?,
        [
            ("enumeration".to_owned(), 0, 0, 0, 0, None, zero),
            ("sbom".to_owned(), 0, 0, 0, 0, zero, zero),
            ("scan".to_owned(), 0, 0, 0, 0, zero, zero),
        ]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_backlog_counts_jobs_per_stage_and_estimates_completion(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "backlog").await?;
    let mut sql = store.sql().await?;
    for (kind, state, count, attempted, finalized) in [
        ("inventory.enumerate", "scheduled", 1, None, None),
        ("inventory.enumerate", "completed", 1, Some(3), Some(2)),
        ("inventory.sbom", "available", 2, None, None),
        ("inventory.sbom", "pending", 1, None, None),
        ("inventory.sbom", "running", 1, Some(1), None),
        ("inventory.sbom", "retryable", 2, Some(2), None),
        // The earliest of four recent completions started 20 min ago: the window stays 15 min.
        ("inventory.sbom", "completed", 1, Some(20), Some(1)),
        ("inventory.sbom", "completed", 3, Some(5), Some(1)),
        // Not recent, not open: no count.
        ("inventory.sbom", "completed", 5, Some(40), Some(30)),
        ("inventory.sbom", "cancelled", 1, Some(4), Some(3)),
        ("scan.artifact", "available", 2, None, None),
        ("scan.artifact", "retryable", 1, Some(2), None),
        ("scan.artifact", "completed", 3, Some(15), Some(1)),
        ("other.kind", "available", 4, None, None),
    ] {
        jobs(&mut sql, kind, state, count, attempted, finalized).await?;
    }

    // As the application login, which alone may run it.
    let mut app = store.database.application().await?;
    let rows = backlog(&mut app).await?;
    // sbom: 4 left at 4 per 15 min is 15 min; scan: 2 + 4 SBOMs left at 3 per 15 min is 30 min.
    assert_eq!(
        rows,
        [
            ("enumeration".to_owned(), 1, 0, 0, 1, None, Some(1800.0)),
            ("sbom".to_owned(), 3, 1, 2, 4, Some(900.0), Some(1800.0)),
            ("scan".to_owned(), 2, 0, 1, 3, Some(1800.0), Some(1800.0)),
        ]
    );

    // Work left and no completion: no estimate, so no pipeline estimate either.
    query("DELETE FROM river.river_job WHERE kind = 'scan.artifact' AND state = 'completed'")
        .execute(&mut sql)
        .await?;
    let rows = backlog(&mut app).await?;
    let estimates: Vec<(Option<f64>, Option<f64>)> =
        rows.iter().map(|row| (row.5, row.6)).collect();
    assert_eq!(estimates, [(None, None), (Some(900.0), None), (None, None)]);

    let public: bool =
        query_scalar("SELECT has_function_privilege('public', 'scan.backlog()', 'EXECUTE')")
            .fetch_one(&mut sql)
            .await?;
    assert!(!public, "PUBLIC may not run scan.backlog()");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_short_window_rates_from_the_earliest_recent_attempt(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "window").await?;
    let mut sql = store.sql().await?;
    let inserted = std::time::Instant::now();
    jobs(&mut sql, "inventory.sbom", "available", 3, None, None).await?;
    // The earliest of two completions started 5 min ago: 3 left at 2 per 300 s is 450 s.
    jobs(&mut sql, "inventory.sbom", "completed", 2, Some(5), Some(1)).await?;
    let mut app = store.database.application().await?;
    let rows = backlog(&mut app).await?;
    // Each second until the query lengthens the window, so the estimate grows by 1.5 s.
    let late = 1.5 * inserted.elapsed().as_secs_f64();
    let sbom = rows
        .iter()
        .find(|row| row.0 == "sbom")
        .ok_or("no sbom row")?;
    let estimate = sbom.5.ok_or("no sbom estimate")?;
    assert!(
        (449.0..=451.0 + late).contains(&estimate),
        "{estimate}, {late} s late"
    );
    Ok(())
}
