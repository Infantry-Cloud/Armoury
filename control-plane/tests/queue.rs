//! Story 1.2 (AC-5): River (`riverqueue =0.5.0`) runs a job that was enqueued
//! in a committed transaction, and never runs one whose transaction rolled back.
//!
//! It runs in the `test-db` gate step against the digest-pinned AGE Pod and uses no Armoury code.
//! A switch to `graphile_worker` (AC-5) changes this file.

use std::{error::Error, time::Duration};

use riverqueue::{
    Client, EventKind, EventReceiver, Job, JobArgs, QueueConfig, WorkContext, WorkOutcome, Workers,
    database::begin_postgres, migrate::PostgresMigrator,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, query_scalar};

/// The longest wait for the committed job to complete.
const RUNS_WITHIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Deserialize, JobArgs, Serialize)]
#[river(kind = "queue_marker")]
struct Marker {
    label: String,
}

/// Records the run in `queue_runs`, so the test counts runs, not completion events.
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
    sqlx::query("INSERT INTO queue_runs (label) VALUES ($1)")
        .bind(&job.args.label)
        .execute(&pool)
        .await?;
    Ok(WorkOutcome::Complete)
}

/// Waits for the completion event of the job `id`.
async fn completion(completed: &mut EventReceiver, id: i64) -> Result<(), Box<dyn Error>> {
    loop {
        let event = completed.recv().await?;
        if event.as_job().map(|event| event.job.id) == Some(id) {
            return Ok(());
        }
    }
}

#[sqlx::test(migrations = false)]
async fn committed_jobs_run_and_rolled_back_jobs_never_run(
    pool: PgPool,
) -> Result<(), Box<dyn Error>> {
    PostgresMigrator::new(pool.clone()).migrate_up().await?;
    sqlx::query("CREATE TABLE queue_runs (label text NOT NULL)")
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

    tokio::time::timeout(RUNS_WITHIN, completion(&mut completed, inserted.id())).await??;
    rolled_back.rollback().await?;
    // A job committed after the rollback: once it has run, the worker has fetched again, so the
    // check waits for an event instead of a fixed time.
    let after = client
        .insert(Marker {
            label: "after".to_owned(),
        })
        .await?;
    tokio::time::timeout(RUNS_WITHIN, completion(&mut completed, after.id())).await??;

    let runs: Vec<String> = query_scalar("SELECT label FROM queue_runs ORDER BY label")
        .fetch_all(&pool)
        .await?;
    let stored: i64 = query_scalar("SELECT count(*) FROM river_job WHERE kind = 'queue_marker'")
        .fetch_one(&pool)
        .await?;
    run.stop().await?;

    assert_eq!(
        runs,
        ["after", "committed"],
        "only the committed jobs run, each once"
    );
    assert_eq!(stored, 2, "the rolled-back job is not stored");
    Ok(())
}
