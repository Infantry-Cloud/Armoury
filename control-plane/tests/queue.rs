//! Acceptance test STORY-1.2 VAL-5 (AC-5): River (`riverqueue =0.5.0`) runs a job that was enqueued
//! in a committed transaction, and never runs one whose transaction rolled back.
//!
//! It runs in the `test-db` gate step against the digest-pinned AGE Pod and uses no Armoury code.
//! ATDD red phase: locked at contract approval. Task T4 activates it by removing the `#[ignore]`
//! line only. A switch to `graphile_worker` (AC-5) changes this file, so it needs Correct Course.

use std::{error::Error, time::Duration};

use riverqueue::{
    Client, EventKind, Job, JobArgs, QueueConfig, WorkContext, WorkOutcome, Workers,
    database::begin_postgres, migrate::PostgresMigrator,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, query_scalar};

/// The longest wait for the committed job to complete.
const RUNS_WITHIN: Duration = Duration::from_secs(60);
/// The observation window after the committed job ran (VAL-5).
const OBSERVE_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Deserialize, JobArgs, Serialize)]
#[river(kind = "val_5_marker")]
struct Marker {
    label: String,
}

/// Records the run in `val_5_runs`, so the test counts runs, not completion events.
async fn record_run(
    context: WorkContext,
    job: Job<Marker>,
) -> Result<WorkOutcome, riverqueue::Error> {
    let pool = context
        .client()
        .and_then(|client| client.database().as_postgres())
        .ok_or(riverqueue::Error::ClientStopped)?
        .pool()
        .clone();
    sqlx::query("INSERT INTO val_5_runs (label) VALUES ($1)")
        .bind(&job.args.label)
        .execute(&pool)
        .await?;
    Ok(WorkOutcome::Complete)
}

#[sqlx::test(migrations = false)]
#[ignore = "ATDD red phase: task T4 activates this test"]
async fn val_5_committed_jobs_run_and_rolled_back_jobs_never_run(
    pool: PgPool,
) -> Result<(), Box<dyn Error>> {
    PostgresMigrator::new(pool.clone()).migrate_up().await?;
    sqlx::query("CREATE TABLE val_5_runs (label text NOT NULL)")
        .execute(&pool)
        .await?;

    let mut workers = Workers::new();
    workers.add_fn(record_run)?;
    let client = Client::builder(pool.clone())
        .workers(workers)
        .queue("default", QueueConfig::new(2))
        .build()?;
    let mut completed = client.subscribe(&[EventKind::JobCompleted])?;
    let mut run = client.start()?;

    // This transaction stays open while the worker fetches, then rolls back.
    let mut rolled_back = begin_postgres(&pool).await?;
    client
        .insert(Marker {
            label: "rolled_back".to_owned(),
        })
        .tx(&mut rolled_back)
        .await?;

    let mut committed = begin_postgres(&pool).await?;
    let inserted = client
        .insert(Marker {
            label: "committed".to_owned(),
        })
        .tx(&mut committed)
        .await?;
    committed.commit().await?;

    let committed_ran = async {
        loop {
            let event = completed.recv().await?;
            if event.as_job().map(|event| event.job.id) == Some(inserted.id()) {
                return Ok::<(), Box<dyn Error>>(());
            }
        }
    };
    tokio::time::timeout(RUNS_WITHIN, committed_ran).await??;
    rolled_back.rollback().await?;
    tokio::time::sleep(OBSERVE_AFTER).await;

    let runs: Vec<String> = query_scalar("SELECT label FROM val_5_runs ORDER BY label")
        .fetch_all(&pool)
        .await?;
    let stored: i64 = query_scalar("SELECT count(*) FROM river_job WHERE kind = 'val_5_marker'")
        .fetch_one(&pool)
        .await?;
    run.stop().await?;

    assert_eq!(runs, ["committed"], "only the committed job runs, and once");
    assert_eq!(stored, 1, "the rolled-back job is not stored");
    Ok(())
}
