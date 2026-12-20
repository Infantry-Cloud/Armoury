//! The signature check job: the pinned cosign verifies one artifact's digest once per trusted
//! signer, and the result row and its `artifact.signature_checked` entry commit together; a check
//! that could not run is recorded as `failed`, then River retries it.

use std::time::Duration;

use riverqueue::{
    Job, JobArgs, WorkCancelled, WorkContext, WorkError, WorkOutcome, Worker, WorkerTimeout,
    jiff::Timestamp,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Signatures,
    cosign::{self, RUN_FOLDER},
    guard::{self, Guard},
    in_scope,
    outcome::{Outcome, State, classify, combine, confirmed, guarded},
    policy,
    record::{Checked, record},
    signer::Signer,
};
use crate::{
    inventory::{
        Credentials, Error, Failure, FailureCode, connector::Connector, enumerate::backoff,
    },
    tools,
};

/// One cosign call; a registry read and a local verification take seconds.
const COSIGN_TIMEOUT: Duration = Duration::from_secs(120);
/// NOTE: must stay below the queue's rescue time (`main.rs`).
const JOB_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// An attempt ends itself before River's timeout aborts it.
const DEADLINE: Duration = Duration::from_secs(19 * 60);
/// The cosign calls of one attempt end in time for its result to be recorded before `DEADLINE`.
const CALLS_BUDGET: Duration = Duration::from_secs(18 * 60);
/// The control plane's own read of the registry's signature list, inside the rest of `DEADLINE`.
const LISTING_TIMEOUT: Duration = Duration::from_secs(45);

/// Checks one artifact; the policy version keeps a check queued by a newer version apart from one
/// that runs for an older version.
#[derive(Clone, Debug, Deserialize, Serialize, JobArgs)]
#[river(
    kind = "inventory.signature",
    queue = "signatures",
    max_attempts = 5,
    unique(by_args, by_state(available, pending, running, retryable, scheduled))
)]
pub struct Check {
    pub artifact_id: Uuid,
    pub policy_version: i64,
}

struct Artifact {
    connection_id: Option<Uuid>,
    repository: String,
    digest: String,
    artifact_type: String,
    media_type: Option<String>,
    removed: bool,
}

#[derive(Clone, Debug)]
pub struct Checker {
    signatures: Signatures,
}

impl Checker {
    pub fn new(signatures: Signatures) -> Self {
        Self { signatures }
    }

    async fn check(&self, args: &Check) -> Result<(), Error> {
        let pool = self.signatures.inventory.store.pool();
        let Some(artifact) = artifact(pool, args.artifact_id).await? else {
            return Ok(());
        };
        // A deleted connection takes its artifacts out of Software, so they are not checked.
        let unlisted = artifact.removed || artifact.connection_id.is_none();
        if unlisted || !in_scope(&artifact.artifact_type, artifact.media_type.as_deref()) {
            return Ok(());
        }
        let policy = policy::current(&mut *pool.acquire().await?).await?;
        // A newer version queued its own check; an empty policy checks nothing (`no_policy`).
        if policy.version > args.policy_version || policy.signers.is_empty() {
            return Ok(());
        }
        let outcomes = match self.verify(&artifact, &policy.signers).await {
            Ok(outcomes) => outcomes,
            Err(reason) => vec![(String::new(), Outcome::Failed(reason))],
        };
        let (state, signer, reason) = combine(&outcomes);
        let result = Checked {
            state,
            signer: signer.as_deref(),
            reason: reason.as_deref(),
            policy_version: policy.version,
            cosign_version: self.signatures.cosign_version.as_deref(),
        };
        record(pool, args.artifact_id, &artifact.digest, &result).await?;
        match reason {
            Some(reason) if state == State::Failed => {
                tracing::warn!(artifact_id = %args.artifact_id, reason, "the signature check could not run");
                Err(Error::Unchecked(reason))
            }
            _ => {
                tracing::info!(artifact_id = %args.artifact_id, state = state.name(), policy_version = policy.version, "signature checked");
                Ok(())
            }
        }
    }

    /// Each signer's outcome in policy order, up to the first that verifies or finds no signature;
    /// Err: no call could run.
    async fn verify(
        &self,
        artifact: &Artifact,
        signers: &[Signer],
    ) -> Result<Vec<(String, Outcome)>, String> {
        if self.signatures.cosign_version.is_none() {
            return Err("cosign did not report its version when the control plane started".into());
        }
        let store = &self.signatures.inventory.store;
        let found = match artifact.connection_id {
            Some(connection) => store.target(connection).await.map_err(|e| e.to_string())?,
            None => None,
        };
        let (Some(connection), Some((target, sealed))) = (artifact.connection_id, found) else {
            return Err("its registry connection was deleted".to_owned());
        };
        let credentials = match sealed {
            None => Credentials::default(),
            Some(sealed) => self
                .signatures
                .inventory
                .keys
                .open(connection, &sealed)
                .ok()
                .and_then(|plain| serde_json::from_slice(&plain).ok())
                .ok_or("the stored credentials do not open with the configured master key")?,
        };
        let endpoints = &self.signatures.inventory.endpoints;
        let connector = Connector::open(&target, &credentials, endpoints)
            .await
            .map_err(|failure| failure.redacted(&credentials.secrets()).message)?;
        let registry = connector
            .registry()
            .ok_or("its connection is no registry")?;
        let access = registry.pull_access();
        let mut secrets = credentials.secrets();
        secrets.extend(connector.secrets());
        let guard = Guard::start(guard::service_hosts(&self.signatures.trusted_root))
            .await
            .map_err(|error| format!("cosign's proxy guard: {error}"))?;
        let target = cosign::Target {
            access: &access,
            repository: &artifact.repository,
            digest: &artifact.digest,
            trusted_root: &self.signatures.trusted_root,
            proxy: guard.url(),
        };
        let mut outcomes = Vec::new();
        let started = std::time::Instant::now();
        for signer in signers {
            // An attempt that ran out of time records nothing, so it stops before its deadline.
            if started.elapsed() + COSIGN_TIMEOUT + LISTING_TIMEOUT > CALLS_BUDGET {
                let late = "the check ran out of time before it reached this signer";
                outcomes.push((signer.label(), Outcome::Failed(late.to_owned())));
                break;
            }
            let folder = tools::RunFolder::create(&std::env::temp_dir(), RUN_FOLDER)
                .map_err(|error| format!("cosign's run folder: {error}"))?;
            let (args, env) = cosign::prepare(&target, signer, folder.path())
                .map_err(|error| format!("cosign's run folder: {error}"))?;
            let run = tools::run(tools::Invocation {
                program: &self.signatures.cosign,
                args,
                env,
                timeout: COSIGN_TIMEOUT,
                workdir: folder.path(),
            })
            .await;
            // Classified on the tail that `tools` keeps, before the cut of a stored reason.
            let said = guarded(classify(run, &artifact.digest), guard.take_failure());
            // "No signatures found" is the same for every signer, so the loop ends with it.
            let last = matches!(said, Outcome::Verified | Outcome::NotSigned);
            let outcome = match said {
                Outcome::Failed(reason) => Outcome::Failed(redacted(&reason, &secrets, &folder)),
                Outcome::NotSigned => {
                    let read =
                        registry.lists_signature_bundle(&artifact.repository, &artifact.digest);
                    confirmed(match tokio::time::timeout(LISTING_TIMEOUT, read).await {
                        Ok(listed) => listed.map_err(|failure| failure.redacted(&secrets).message),
                        Err(_) => Err(format!("no answer within {} s", LISTING_TIMEOUT.as_secs())),
                    })
                }
                outcome => outcome,
            };
            drop(folder);
            outcomes.push((signer.label(), outcome));
            if last {
                break;
            }
        }
        Ok(outcomes)
    }
}

impl Worker<Check> for Checker {
    type Error = Error;

    fn next_retry(&self, job: &Job<Check>, _: &WorkError, _: Timestamp) -> Option<Duration> {
        Some(backoff(job.row.attempt))
    }

    fn timeout(&self, _: &Job<Check>) -> WorkerTimeout {
        WorkerTimeout::After(JOB_TIMEOUT)
    }

    async fn work(&self, context: WorkContext, job: Job<Check>) -> Result<WorkOutcome, Error> {
        let attempt = tokio::time::timeout(DEADLINE, self.check(&job.args));
        // At shutdown the attempt stops at once: dropping it kills cosign and removes its folder.
        let result = tokio::select! {
            () = context.cancellation_token().cancelled() => return Err(WorkCancelled.into()),
            finished = attempt => finished.unwrap_or(Err(Error::Late(DEADLINE))),
        };
        result.map(|()| WorkOutcome::Complete)
    }
}

/// A failure reason as it may be stored: run-folder paths steadied, secrets redacted, its tail kept.
fn redacted(reason: &str, secrets: &[String], folder: &tools::RunFolder) -> String {
    let steady = tools::steady(reason, folder.path());
    Failure::new(FailureCode::ProviderError, steady)
        .redacted_tail(secrets)
        .message
}

async fn artifact(pool: &PgPool, id: Uuid) -> Result<Option<Artifact>, Error> {
    type Row = (Option<Uuid>, String, String, String, Option<String>, bool);
    let row: Option<Row> = sqlx::query_as(
        "SELECT connection_id, repository, digest, artifact_type, media_type, \
         removed_at IS NOT NULL FROM inventory.artifacts WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(connection_id, repository, digest, artifact_type, media_type, removed)| Artifact {
            connection_id,
            repository,
            digest,
            artifact_type,
            media_type,
            removed,
        },
    ))
}
