//! The SBOM job: Syft, run only here in the control plane, makes one SBOM per artifact; it is
//! stored by digest, its packages are indexed and `sbom.generated` records it in the ledger.

mod store;
mod syft;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use armoury_httpapi::models::FailureCode;
use riverqueue::{
    Job, JobArgs, WorkCancelled, WorkContext, WorkError, WorkOutcome, Worker, WorkerTimeout,
    jiff::Timestamp,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Credentials, Error, Failure, Inventory, discovery::Session, enumerate::backoff};
use crate::tools;
use syft::{parse, platform, redact, syft_call};

/// The River queue of the SBOM jobs; its worker count bounds the concurrent Syft runs.
pub const SBOM_QUEUE: &str = "sbom";
const SYFT_TIMEOUT: Duration = Duration::from_secs(20 * 60);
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

/// One private folder per Syft run (its HOME, TMPDIR and layer downloads), removed on drop.
struct Workdir(PathBuf);

impl Workdir {
    fn create() -> Result<Self, Error> {
        use std::os::unix::fs::DirBuilderExt;
        let path = std::env::temp_dir().join(format!("{RUN_FOLDER}{}", Uuid::now_v7()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|error| Error::Tool(tools::Error::Io(error)))?;
        Ok(Self(path))
    }
}

impl Drop for Workdir {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!(folder = %self.0.display(), %error, "removing the Syft folder failed");
        }
    }
}

/// Removes the run folders under `temp` that a killed process left behind (SIGKILL, OOM kill);
/// call before the queue starts, so no run of this process is removed.
pub fn sweep_run_folders(temp: &Path) -> usize {
    let entries = match std::fs::read_dir(temp) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(folder = %temp.display(), %error, "listing old Syft folders failed");
            return 0;
        }
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(RUN_FOLDER) {
            continue;
        }
        match std::fs::remove_dir_all(entry.path()) {
            Ok(()) => removed += 1,
            Err(error) => {
                tracing::warn!(folder = %entry.path().display(), %error, "removing an old Syft folder failed");
            }
        }
    }
    if removed > 0 {
        tracing::info!(removed, folder = %temp.display(), "removed Syft folders that a killed process left");
    }
    removed
}

#[derive(Clone, Debug)]
pub struct Generator {
    inventory: Inventory,
    syft: PathBuf,
}

impl Generator {
    pub fn new(inventory: Inventory, syft: PathBuf) -> Self {
        Self { inventory, syft }
    }

    async fn generate(&self, id: Uuid) -> Result<WorkOutcome, Error> {
        let pool = self.inventory.store.pool();
        let Some(artifact) = store::artifact(pool, id).await? else {
            return Ok(WorkOutcome::Complete);
        };
        if artifact.done {
            return Ok(WorkOutcome::Complete);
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
        let session = Session::open(&target, &credentials, &self.inventory.endpoints)
            .await
            .map_err(|failure| Error::Registry(failure.redacted(&credentials.secrets())))?;
        let mut secrets = credentials.secrets();
        secrets.extend(session.secrets());
        let manifest = session
            .manifest(&artifact.repository, &artifact.digest)
            .await
            .map_err(|failure| Error::Registry(failure.redacted(&secrets)))?;
        let platform = platform(&manifest);
        let access = session.pull_access();
        let workdir = Workdir::create()?;
        let (args, env) = syft_call(
            &access,
            &artifact.repository,
            &artifact.digest,
            platform.as_deref(),
            &workdir.0,
        );
        let output = tools::run(tools::Invocation {
            program: &self.syft,
            args,
            env,
            timeout: SYFT_TIMEOUT,
            workdir: &workdir.0,
        })
        .await
        .map_err(|error| Error::Tool(redact(error, &secrets, &workdir.0)))?;
        drop(workdir);
        // ponytail: the whole SBOM sits in memory, and a digest under two connections runs Syft
        // twice (DW-86); upgrade path: stream it to the store and reuse a `done` SBOM of the digest.
        let generated = parse(output.stdout)?;
        let packages = generated.packages.len();
        let key = self.inventory.blob.put_content(generated.bytes).await?;
        store::done(
            pool,
            &artifact,
            &key,
            &generated.syft_version,
            &generated.packages,
        )
        .await?;
        tracing::info!(artifact_id = %id, key, packages, syft = generated.syft_version, "SBOM generated");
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
        let attempt = tokio::time::timeout(DEADLINE, self.generate(job.args.artifact_id));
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
        Error::Registry(failure) => format!("the registry refused or failed: {}", failure.message),
        Error::Tool(tools::Error::TimedOut(limit)) => {
            format!(
                "Syft timed out after {} min and was killed",
                limit.as_secs() / 60
            )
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
