//! Story 4.10 helpers: the River jobs of signature checks, how a test waits for them and makes a
//! waiting retry due now.

use std::time::Duration;

use sqlx::{PgConnection, query, query_as, query_scalar};

use super::super::TestResult;

/// Waits until no job of the artifact is open, so a check that was queued has run to its end.
pub async fn jobs_finalised(sql: &mut PgConnection, artifact: &str) -> TestResult {
    let open = "SELECT count(*) FROM river.river_job WHERE args->>'artifact_id' = $1 \
                AND finalized_at IS NULL";
    for _ in 0..480 {
        let count: i64 = query_scalar(open)
            .bind(artifact)
            .fetch_one(&mut *sql)
            .await?;
        if count == 0 {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(format!("jobs of {artifact} are still open").into())
}

/// The artifact's signature check jobs: (state, attempt, max attempts).
pub async fn check_jobs(
    sql: &mut PgConnection,
    artifact: &str,
) -> TestResult<Vec<(String, i16, i16)>> {
    Ok(query_as(
        "SELECT state::text, attempt, max_attempts FROM river.river_job \
         WHERE args->>'artifact_id' = $1 AND kind = 'inventory.signature' \
         ORDER BY id",
    )
    .bind(artifact)
    .fetch_all(sql)
    .await?)
}

/// Polls until the artifact's one check job waits for its retry after `attempt` attempts; gives
/// its attempt limit.
pub async fn waits_for_retry(
    sql: &mut PgConnection,
    artifact: &str,
    attempt: i16,
) -> TestResult<i16> {
    let mut jobs = Vec::new();
    for _ in 0..480 {
        jobs = check_jobs(sql, artifact).await?;
        if let [(state, attempts, limit)] = jobs.as_slice()
            && state == "retryable"
            && *attempts == attempt
        {
            return Ok(*limit);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(format!("no check job of {artifact} waits after attempt {attempt}: {jobs:?}").into())
}

/// Makes the artifact's waiting check jobs due now, instead of after their backoff.
pub async fn run_check_jobs_now(sql: &mut PgConnection, artifact: &str) -> TestResult {
    query(
        "UPDATE river.river_job SET state = 'available', scheduled_at = now() \
         WHERE args->>'artifact_id' = $1 AND kind = 'inventory.signature' \
         AND state IN ('retryable', 'scheduled')",
    )
    .bind(artifact)
    .execute(sql)
    .await?;
    Ok(())
}
