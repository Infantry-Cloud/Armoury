//! The SBOM job: Syft, run only here in the control plane, makes one SBOM per artifact; it is
//! stored by digest, its packages are indexed and `sbom.generated` records it in the ledger.

mod backfill;
pub(crate) mod keys;
mod published;
mod store;
pub(super) mod syft;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use armoury_httpapi::models::FailureCode;
use riverqueue::{
    Client, Job, JobArgs, WorkCancelled, WorkContext, WorkError, WorkOutcome, Worker,
    WorkerTimeout, jiff::Timestamp,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Credentials, Error, Failure, Inventory,
    connector::{Connector, Subject},
    enumerate::backoff,
};
use crate::{postgres::parse_timeout, tools};
pub use backfill::index_missing_keys;
use published::supply;
use syft::{artifact_source, parse, redact};

/// The River queue of the SBOM jobs; its worker count bounds the concurrent Syft runs.
pub const SBOM_QUEUE: &str = "sbom";
/// The Syft timeout without `ARMOURY_SBOM_TIMEOUT` (chart `control-plane.sbom.timeout`).
const DEFAULT_SYFT_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// Leaves room after Syft for the token exchange, the object store and the database.
const JOB_TIMEOUT: Duration = Duration::from_secs(25 * 60);
/// An attempt ends itself before River's timeout aborts it, so its failure is recorded.
const DEADLINE: Duration = Duration::from_secs(24 * 60);
/// The name prefix of the run folders, so a start can remove those a killed process left.
const RUN_FOLDER: &str = "armoury-syft-";
const ACTOR: &str = "system:inventory";
const CONNECTION_DELETED: &str = "connection deleted";

/// Makes the SBOM of one artifact; unique per artifact while not finalised, and never discarded:
/// the last of River's 32767 attempts snoozes instead of failing.
#[derive(Clone, Debug, Deserialize, Serialize, JobArgs)]
#[river(
    kind = "inventory.sbom",
    queue = "sbom",
    max_attempts = 32767,
    unique(by_args, by_state(available, pending, running, retryable, scheduled))
)]
pub struct Sbom {
    pub artifact_id: Uuid,
    /// Check again (Story 2.11): run Syft also when the SBOM is `done`. Left out when false, so
    /// the unique key of an ordinary job stays as it was.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recheck: bool,
}

/// The SBOM worker count: the setting, else the CPUs this process may use (its cgroup CPU
/// limit), at least 2; Err for a setting that is not a positive whole number.
pub fn workers(setting: Option<&str>, cpus: Option<usize>) -> Result<usize, String> {
    match setting.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or_else(|| format!("{value:?} is not a positive whole number")),
        None => Ok(cpus.unwrap_or(0).max(2)),
    }
}

/// How long one Syft run may take: the setting, like `30s` or `20m`, else 20 min; Err for zero
/// or an unreadable value.
pub fn syft_timeout(setting: Option<&str>) -> Result<Duration, String> {
    let Some(value) = setting.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(DEFAULT_SYFT_TIMEOUT);
    };
    // `parse_timeout` reads a bare number as seconds; the documented form always has a unit.
    let has_unit = value.ends_with(['s', 'm', 'h']);
    parse_timeout(value)
        .filter(|timeout| has_unit && !timeout.is_zero())
        .ok_or_else(|| format!("{value:?} is not a positive time like 30s or 20m"))
}

/// Removes the Syft run folders that a killed process left under `temp`; call before the queue starts.
pub fn sweep_run_folders(temp: &Path) -> usize {
    tools::sweep(temp, RUN_FOLDER)
}

#[derive(Clone, Debug)]
pub struct Generator {
    inventory: Inventory,
    syft: PathBuf,
    syft_timeout: Duration,
}

impl Generator {
    pub fn new(inventory: Inventory, syft: PathBuf, syft_timeout: Duration) -> Self {
        Self {
            inventory,
            syft,
            syft_timeout,
        }
    }

    async fn generate(
        &self,
        queue: &Client,
        id: Uuid,
        recheck: bool,
    ) -> Result<WorkOutcome, Error> {
        let pool = self.inventory.store.pool();
        let Some(artifact) = store::artifact(pool, id).await? else {
            return Ok(WorkOutcome::Complete);
        };
        // NOTE: a removed digest is no longer listed (no tag points at it); its job ends without
        // Syft or a failure.
        if (artifact.done && !recheck) || artifact.removed {
            return Ok(WorkOutcome::Complete);
        }
        // NOTE: an OCI artifact type that Syft cannot catalogue is a gap without a pull or a retry.
        if artifact.artifact_type == "oci_artifact" {
            let media_type = artifact.media_type.as_deref().unwrap_or_default();
            if artifact_source(media_type).is_none() {
                store::unsupported(pool, id, media_type).await?;
                tracing::info!(artifact_id = %id, media_type, "SBOM unsupported: Syft cannot catalogue this type");
                return Ok(WorkOutcome::Complete);
            }
        }
        let found = match artifact.connection_id {
            Some(connection) => self.inventory.store.target(connection).await?,
            None => None,
        };
        let (Some(connection), Some((target, sealed))) = (artifact.connection_id, found) else {
            // Nothing can pull the image any more; the reason stays as the coverage gap.
            store::failed(pool, id, CONNECTION_DELETED).await?;
            return Ok(WorkOutcome::Complete);
        };
        let credentials = match sealed {
            None => Credentials::default(),
            Some(sealed) => self
                .inventory
                .keys
                .open(connection, &sealed)
                .ok()
                .and_then(|plain| serde_json::from_slice(&plain).ok())
                .ok_or_else(|| Error::Registry(unreadable()))?,
        };
        let connector = Connector::open(&target, &credentials, &self.inventory.endpoints)
            .await
            .map_err(|failure| Error::Registry(failure.redacted(&credentials.secrets())))?;
        let workdir = tools::RunFolder::create(&std::env::temp_dir(), RUN_FOLDER)?;
        let subject = Subject {
            repository: &artifact.repository,
            digest: &artifact.digest,
            version: artifact.version.as_deref(),
            media_type: artifact.media_type.as_deref(),
        };
        let mut secrets = credentials.secrets();
        secrets.extend(connector.secrets());
        let input = connector
            .syft_input(&subject, workdir.path())
            .await
            .map_err(|error| match error {
                Error::Registry(failure) => Error::Registry(failure.redacted(&secrets)),
                other => other,
            })?;
        secrets.extend(input.secrets);
        let output = tools::run(tools::Invocation {
            program: &self.syft,
            args: input.args,
            env: input.env,
            timeout: self.syft_timeout,
            workdir: workdir.path(),
        })
        .await
        .map_err(|error| Error::Tool(redact(error, &secrets, workdir.path())))?;
        drop(workdir);
        // ponytail: the whole SBOM sits in memory (a package's too), and a digest under two
        // connections runs Syft twice (DW-86); upgrade path: stream it to the store and reuse a
        // `done` SBOM of the digest.
        let (sbom, supplied) = supply(output.stdout, input.published.as_ref())?;
        let generated = parse(sbom)?;
        let packages = generated.packages.len();
        let key = self.inventory.blob.put_content(generated.bytes).await?;
        let done = store::Done {
            key: &key,
            syft_version: &generated.syft_version,
            packages: &generated.packages,
            keys: &generated.keys,
            caveats: &input.caveats,
            built_at: generated.built_at,
            direct_count: generated.direct_count,
        };
        store::done(pool, queue, &artifact, &done).await?;
        tracing::info!(artifact_id = %id, key, packages, spawn_ms = tools::millis(output.spawn), run_ms = tools::millis(output.elapsed), syft = generated.syft_version, caveats = ?input.caveats, published_package = supplied.as_str(), "SBOM generated");
        Ok(WorkOutcome::Complete)
    }

    /// Stores the reason (best effort), then gives River the error, so the job retries after its
    /// backoff, or a snooze on the last attempt, so it is never discarded.
    async fn failed(&self, job: &Job<Sbom>, error: Error) -> Result<WorkOutcome, Error> {
        let id = job.args.artifact_id;
        let reason = reason(&error);
        let wait = backoff(job.row.attempt);
        tracing::warn!(artifact_id = %id, reason, retry_in = ?wait, "SBOM generation failed");
        if let Err(write) = store::failed(self.inventory.store.pool(), id, &reason).await {
            tracing::warn!(artifact_id = %id, error = %write, "recording the SBOM failure failed");
        }
        if job.row.attempt >= job.row.max_attempts {
            return Ok(WorkOutcome::Snooze(wait));
        }
        Err(error)
    }
}

impl Worker<Sbom> for Generator {
    type Error = Error;

    fn next_retry(&self, job: &Job<Sbom>, _: &WorkError, _: Timestamp) -> Option<Duration> {
        Some(backoff(job.row.attempt))
    }

    fn timeout(&self, _: &Job<Sbom>) -> WorkerTimeout {
        WorkerTimeout::After(JOB_TIMEOUT)
    }

    async fn work(&self, context: WorkContext, job: Job<Sbom>) -> Result<WorkOutcome, Error> {
        let Some(queue) = context.client() else {
            return self.failed(&job, Error::Detached).await;
        };
        let attempt = tokio::time::timeout(
            DEADLINE,
            self.generate(queue, job.args.artifact_id, job.args.recheck),
        );
        // At shutdown the attempt stops at once: dropping it kills Syft and removes its folder.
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

/// What the artifact shows as the reason of its coverage gap, in plain words.
fn reason(error: &Error) -> String {
    match error {
        Error::Registry(failure) if failure.code == FailureCode::CredentialsUnreadable => {
            failure.message.clone()
        }
        Error::Registry(failure) => {
            format!(
                "the registry or feed refused or failed: {}",
                failure.message
            )
        }
        Error::Archive(refusal) => format!("the package archive was refused: {refusal}"),
        Error::Tool(tools::Error::TimedOut(limit)) => {
            // The limit is a setting (`ARMOURY_SBOM_TIMEOUT`), so it can be below one minute.
            let limit = match limit.as_secs() {
                seconds if seconds < 60 => format!("{seconds} s"),
                seconds => format!("{} min", seconds / 60),
            };
            format!("Syft timed out after {limit} and was killed")
        }
        Error::Tool(tools::Error::Exit { code, stderr }) => match code {
            Some(code) => format!("Syft exited with status {code}: {stderr}"),
            None => format!("Syft was stopped by a signal: {stderr}"),
        },
        Error::Tool(other) => format!("Syft could not run: {other}"),
        Error::Json(error) => format!("Syft's output is not a syft-json SBOM: {error}"),
        Error::Blob(error) => format!("the object store did not store the SBOM: {error}"),
        Error::Late(limit) => format!(
            "SBOM generation did not finish within {} min and was stopped",
            limit.as_secs() / 60
        ),
        _ => {
            "Armoury could not read or record this SBOM in its database; it tries again".to_owned()
        }
    }
}

fn unreadable() -> Failure {
    Failure::new(
        FailureCode::CredentialsUnreadable,
        "the stored credentials do not open with the configured master key",
    )
}

#[cfg(test)]
mod tests;
