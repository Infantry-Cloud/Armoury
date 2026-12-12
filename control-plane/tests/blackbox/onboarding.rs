//! Story 2.5 helpers: a short re-enumeration interval, and waiting for artifacts, their removal
//! and enumeration runs.

use std::time::{Duration, Instant};

use sqlx::{PgConnection, query_scalar};

use super::TestResult;

/// How long a change in the registry may take to show: a few 10 s intervals and their runs.
// NOTE: well below the 15 min default interval; a run over a slow test-DB port-forward took more than 60 s (DW-119).
pub const NOTICED_WITHIN: Duration = Duration::from_secs(180);

/// The `serve` environment of a 10 s re-enumeration interval.
/// NOTE: a run through the test database's port-forward takes 4 to 12 s; a shorter interval
/// runs ticks back to back and starves the 5-connection pool (CI run 47677948698).
pub fn every_ten_seconds() -> Vec<(&'static str, Option<String>)> {
    vec![("ARMOURY_REENUMERATE_INTERVAL", Some("10s".to_owned()))]
}

/// Polls until an artifact of `digest` exists; gives its ID.
pub async fn artifact_appears(sql: &mut PgConnection, digest: &str) -> TestResult<String> {
    let started = Instant::now();
    while started.elapsed() < NOTICED_WITHIN {
        let found: Option<String> =
            query_scalar("SELECT id::text FROM inventory.artifacts WHERE digest = $1")
                .bind(digest)
                .fetch_optional(&mut *sql)
                .await?;
        if let Some(id) = found {
            return Ok(id);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(format!("no artifact of {digest} within {NOTICED_WITHIN:?}").into())
}

/// The count that `statement` gives for the ID `id` (`$1`).
pub async fn count(sql: &mut PgConnection, statement: &'static str, id: &str) -> TestResult<i64> {
    Ok(query_scalar(statement).bind(id).fetch_one(sql).await?)
}

/// Whether the artifact is marked no longer present.
pub async fn is_removed(sql: &mut PgConnection, artifact: &str) -> TestResult<bool> {
    Ok(
        query_scalar("SELECT removed_at IS NOT NULL FROM inventory.artifacts WHERE id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?,
    )
}

/// Polls until the artifact's removal is `removed`; false after `NOTICED_WITHIN`.
pub async fn removal_becomes(
    sql: &mut PgConnection,
    artifact: &str,
    removed: bool,
) -> TestResult<bool> {
    let started = Instant::now();
    while started.elapsed() < NOTICED_WITHIN {
        if is_removed(&mut *sql, artifact).await? == removed {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// The ledger entries of `entry_type` about the artifact.
pub async fn entries(sql: &mut PgConnection, entry_type: &str, artifact: &str) -> TestResult<i64> {
    Ok(query_scalar(
        "SELECT count(*) FROM evidence.ledger WHERE entry_type = $1 AND subject = 'artifact:' || $2",
    )
    .bind(entry_type)
    .bind(artifact)
    .fetch_one(sql)
    .await?)
}

/// The completed River jobs of `kind`.
pub async fn completed_jobs(sql: &mut PgConnection, kind: &str) -> TestResult<i64> {
    Ok(
        query_scalar(
            "SELECT count(*) FROM river.river_job WHERE kind = $1 AND state = 'completed'",
        )
        .bind(kind)
        .fetch_one(sql)
        .await?,
    )
}

/// Polls until the leader's start tick of re-enumeration has completed; false after `NOTICED_WITHIN`.
pub async fn reenumerated_at_start(sql: &mut PgConnection) -> TestResult<bool> {
    let started = Instant::now();
    while started.elapsed() < NOTICED_WITHIN {
        if completed_jobs(&mut *sql, "inventory.reenumerate").await? > 0 {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// Waits until `runs` more jobs of `kind` have completed, each within `NOTICED_WITHIN` of the last.
/// NOTE: one bound for all runs failed on a loaded runner (DW-98); each run must still follow in time.
async fn more_completed(sql: &mut PgConnection, kind: &str, runs: i64) -> TestResult {
    let mut done = completed_jobs(&mut *sql, kind).await?;
    let target = done + runs;
    let mut since = Instant::now();
    while done < target {
        if since.elapsed() > NOTICED_WITHIN {
            let missing = target - done;
            return Err(format!(
                "{missing} of {runs} more {kind} jobs missing: none within {NOTICED_WITHIN:?}"
            )
            .into());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        let now = completed_jobs(&mut *sql, kind).await?;
        if now > done {
            done = now;
            since = Instant::now();
        }
    }
    Ok(())
}

/// Waits until `runs` more enumerations have completed, none started by a test.
pub async fn more_enumerations(sql: &mut PgConnection, runs: i64) -> TestResult {
    more_completed(sql, "inventory.enumerate", runs).await
}

/// Waits until `runs` more re-enumeration ticks have completed.
pub async fn more_reenumerations(sql: &mut PgConnection, runs: i64) -> TestResult {
    more_completed(sql, "inventory.reenumerate", runs).await
}
