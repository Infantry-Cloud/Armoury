//! Scan capability: the scan job runs the pinned Grype, only here in the control plane, with one
//! fleet-wide call on a stored SBOM and the current DB, and stores its findings and `scan.completed`;
//! `osv` adds the findings of OSV records that Grype misses (Story 4.13).

mod grype;
mod osv;
mod store;

pub use grype::Cvss;
pub use osv::follow as follow_osv;

use std::{path::PathBuf, time::Duration};

use riverqueue::{
    Job, JobArgs, WorkCancelled, WorkContext, WorkError, WorkOutcome, Worker, WorkerTimeout,
    jiff::Timestamp,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{blob, enrichment::OsvMode, feeds, inventory::backoff, tools};
use grype::{SBOM_FILE, grype_call, parse, redact};

/// The River queue of the scan jobs.
pub const QUEUE: &str = "scan";
/// The fewest concurrent Grype runs unless set, also with a CPU limit of 1.
const MIN_WORKERS: usize = 2;
const GRYPE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const JOB_TIMEOUT: Duration = Duration::from_secs(12 * 60);
/// An attempt ends itself before River's timeout aborts it, so its failure is recorded.
const DEADLINE: Duration = Duration::from_secs(11 * 60);
/// The name prefix of the run folders, so a start can remove those a killed process left.
pub const RUN_FOLDER: &str = "armoury-grype-";
const ACTOR: &str = "system:scan";
/// When a scan runs again after a newer DB activated during it.
const NEWER_DB_AGAIN: Duration = Duration::from_secs(1);
/// How long the start's backfill waits for the database before it tries again.
const BACKFILL_RETRY: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("scan store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("job queue: {0}")]
    Queue(#[from] riverqueue::Error),
    #[error("Grype: {0}")]
    Tool(#[from] tools::Error),
    #[error("object store: {0}")]
    Blob(#[from] blob::Error),
    #[error("feeds: {0}")]
    Feeds(#[from] feeds::Error),
    #[error("JSON: {0}")]
    Json(serde_json::Error),
    /// Creating the run folder or writing the SBOM into it failed.
    #[error("the run folder: {0}")]
    RunFolder(std::io::Error),
    #[error("Grype used the DB {used}, not the current {current}")]
    OtherDatabase { used: String, current: String },
    /// The client stops: River makes the job available again without using an attempt.
    #[error("job stopped: {0}")]
    Cancelled(#[from] WorkCancelled),
    #[error("the attempt did not finish within {} s", .0.as_secs())]
    Late(Duration),
}

/// Scans the stored SBOM of one artifact; unique per artifact while not finalised, and never
/// discarded: the last of River's 32767 attempts snoozes instead of failing.
#[derive(Clone, Debug, Deserialize, Serialize, JobArgs)]
#[river(
    kind = "scan.artifact",
    queue = "scan",
    max_attempts = 32767,
    unique(by_args, by_state(available, pending, running, retryable, scheduled))
)]
pub struct Scan {
    pub artifact_id: Uuid,
}

#[derive(Clone, Debug)]
pub struct Scanner {
    pool: sqlx::PgPool,
    blob: blob::Store,
    feeds: feeds::Feeds,
    grype: PathBuf,
    /// The instance's own OSV mode, never a bundle's: `fleet` and `full` make OSV findings.
    osv_mode: OsvMode,
}

/// The scan worker count (`ARMOURY_SCAN_WORKERS`): the setting, else the CPUs this process may use
/// (one Grype run uses one), at least 2; Err for a setting that is not a positive whole number.
pub fn workers(setting: Option<&str>, cpus: Option<usize>) -> Result<usize, String> {
    match setting.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or_else(|| format!("{value:?} is not a positive whole number")),
        None => Ok(cpus.unwrap_or(0).max(MIN_WORKERS)),
    }
}

impl Scanner {
    pub fn new(
        pool: sqlx::PgPool,
        blob: blob::Store,
        feeds: feeds::Feeds,
        grype: PathBuf,
        osv_mode: OsvMode,
    ) -> Self {
        Self {
            pool,
            blob,
            feeds,
            grype,
            osv_mode,
        }
    }

    async fn scan(&self, id: Uuid, attempt: i32) -> Result<WorkOutcome, Error> {
        let Some(sbom) = store::sbom(&self.pool, id).await? else {
            // The SBOM's success enqueues the scan again.
            return Ok(WorkOutcome::Complete);
        };
        let Some(database) = self.feeds.current()? else {
            let reason = self.feeds.missing_reason();
            store::not_done(&self.pool, id, "no_database", reason).await?;
            // Air-gapped, the bundle import enqueues again (Story 4.6); connected, the download ends.
            return Ok(if self.feeds.air_gapped() {
                WorkOutcome::Complete
            } else {
                WorkOutcome::Snooze(backoff(attempt))
            });
        };
        let bytes = self.blob.get_content(&sbom.object_key).await?;
        let folder = tools::RunFolder::create(&std::env::temp_dir(), RUN_FOLDER).map_err(
            |error| match error {
                tools::Error::Io(io) | tools::Error::Spawn(io) => Error::RunFolder(io),
                other => Error::Tool(other),
            },
        )?;
        std::fs::write(folder.path().join(SBOM_FILE), bytes).map_err(Error::RunFolder)?;
        let (args, env) = grype_call(folder.path(), &database.folder);
        let output = tools::run(tools::Invocation {
            program: &self.grype,
            args,
            env,
            timeout: GRYPE_TIMEOUT,
            workdir: folder.path(),
        })
        .await
        .map_err(|error| Error::Tool(redact(error, folder.path())))?;
        drop(folder);
        // ponytail: the whole output sits in memory (DW-86); upgrade path: stream it to the store.
        let scanned = parse(&output.stdout).map_err(Error::Json)?;
        if scanned.db_version != database.version {
            return Err(Error::OtherDatabase {
                used: scanned.db_version,
                current: database.version,
            });
        }
        let key = self.blob.put_content(output.stdout).await?;
        let done = store::Done {
            artifact_id: id,
            sbom_digest: &sbom.sbom_digest,
            grype_version: &scanned.grype_version,
            db_version: &scanned.db_version,
            output_key: &key,
            findings: &scanned.findings,
            osv_mode: self.osv_mode,
        };
        store::done(&self.pool, &done).await?;
        tracing::info!(artifact_id = %id, key, findings = scanned.findings.len(), spawn_ms = tools::millis(output.spawn), run_ms = tools::millis(output.elapsed), grype = scanned.grype_version, db = scanned.db_version, "SBOM scanned");
        // NOTE: a newer DB activated during this run; its re-evaluation could not enqueue this job
        // again while it ran (unique while open), so the job runs once more on the newest DB.
        if self
            .feeds
            .current()?
            .is_some_and(|current| current.version != database.version)
        {
            return Ok(WorkOutcome::Snooze(NEWER_DB_AGAIN));
        }
        Ok(WorkOutcome::Complete)
    }

    /// Stores the reason (best effort), then gives River the error, so the job retries after its
    /// backoff, or a snooze on the last attempt, so it is never discarded.
    async fn failed(&self, job: &Job<Scan>, error: Error) -> Result<WorkOutcome, Error> {
        let id = job.args.artifact_id;
        let reason = reason(&error);
        let wait = backoff(job.row.attempt);
        tracing::warn!(artifact_id = %id, reason, retry_in = ?wait, "scan failed");
        if let Err(write) = store::not_done(&self.pool, id, "scan_failed", &reason).await {
            tracing::warn!(artifact_id = %id, error = %write, "recording the scan failure failed");
        }
        if job.row.attempt >= job.row.max_attempts {
            return Ok(WorkOutcome::Snooze(wait));
        }
        Err(error)
    }
}

impl Worker<Scan> for Scanner {
    type Error = Error;

    fn next_retry(&self, job: &Job<Scan>, _: &WorkError, _: Timestamp) -> Option<Duration> {
        Some(backoff(job.row.attempt))
    }

    fn timeout(&self, _: &Job<Scan>) -> WorkerTimeout {
        WorkerTimeout::After(JOB_TIMEOUT)
    }

    async fn work(&self, context: WorkContext, job: Job<Scan>) -> Result<WorkOutcome, Error> {
        let attempt =
            tokio::time::timeout(DEADLINE, self.scan(job.args.artifact_id, job.row.attempt));
        // At shutdown the attempt stops at once: dropping it kills Grype and removes its folder.
        let result = tokio::select! {
            () = context.cancellation_token().cancelled() => return Err(WorkCancelled.into()),
            finished = attempt => finished.unwrap_or(Err(Error::Late(DEADLINE))),
        };
        match result {
            Err(error) => self.failed(&job, error).await,
            outcome => outcome,
        }
    }
}

/// At start: a scan for each stored SBOM without a `done` one (Story 2.3's included); waits for the database.
pub async fn enqueue_missing(pool: sqlx::PgPool, queue: riverqueue::Client) {
    loop {
        match store::enqueue_missing(&pool, &queue).await {
            Ok(enqueued) => {
                tracing::info!(enqueued, "scans enqueued for the stored SBOMs without one");
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "enqueueing the missing scans failed; trying again");
                tokio::time::sleep(BACKFILL_RETRY).await;
            }
        }
    }
}

/// What the artifact shows as the reason of its coverage gap, in plain words.
fn reason(error: &Error) -> String {
    match error {
        Error::Tool(tools::Error::TimedOut(limit)) => format!(
            "Grype timed out after {} min and was killed",
            limit.as_secs() / 60
        ),
        Error::Tool(tools::Error::Exit { code, stderr }) => match code {
            Some(code) => format!("Grype exited with status {code}: {stderr}"),
            None => format!("Grype was stopped by a signal: {stderr}"),
        },
        Error::Tool(other) => format!("Grype could not run: {other}"),
        Error::Json(error) => format!("Grype's output is not a JSON scan result: {error}"),
        Error::Blob(error) => {
            format!("the object store did not give the SBOM or keep the scan: {error}")
        }
        Error::OtherDatabase { .. } => error.to_string(),
        Error::Feeds(error) => {
            format!("Armoury could not read its vulnerability database folder: {error}")
        }
        Error::RunFolder(error) => {
            format!("Armoury could not write the SBOM into Grype's run folder: {error}")
        }
        Error::Late(limit) => format!(
            "the scan did not finish within {} min and was stopped",
            limit.as_secs() / 60
        ),
        _ => {
            "Armoury could not read or record this scan in its database; it tries again".to_owned()
        }
    }
}

#[cfg(test)]
mod tests;
