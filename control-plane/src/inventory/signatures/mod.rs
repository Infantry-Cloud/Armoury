//! Artifact signatures (Story 4.10, FR32): the fleet-wide signature policy (Settings or Helm), the
//! check job that runs the pinned `cosign verify` on each registry artifact in scope, and the
//! triggers: first discovery, Check again and each policy change. Results are shown only (O13).

mod api;
mod cosign;
mod guard;
mod job;
mod outcome;
mod policy;
mod record;
mod signer;

#[cfg(test)]
mod tests;

use std::{path::PathBuf, sync::Arc, time::Duration};

use riverqueue::Client;
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{Error, Inventory};
use crate::tools;
pub use job::{Check, Checker};
use signer::Signer;

/// The River queue of the checks; its worker count bounds the concurrent cosign runs.
pub const QUEUE: &str = "signatures";
pub const WORKERS: usize = 2;
/// The Helm list `control-plane.signatures.trustedSigners` as JSON.
const TRUSTED_SIGNERS_SETTING: &str = "ARMOURY_SIGNATURES_TRUSTED_SIGNERS";
/// The Helm value `control-plane.signatures.trustedRoot`: a Sigstore trusted root (JSON text).
const TRUSTED_ROOT_SETTING: &str = "ARMOURY_SIGNATURES_TRUSTED_ROOT";
/// O8: `targets/trusted_root.json` of sigstore/root-signing at commit
/// c9bda74ad2221f938f7d2e0295ca3aad2da710a8; `tests.rs` checks its SHA-256.
const BUILT_IN_ROOT: &str = include_str!("assets/trusted_root.json");
const TRUSTED_ROOT_MEDIA_TYPE: &str = "application/vnd.dev.sigstore.trustedroot+json";
const BUILT_IN_ROOT_SHA256: &str =
    "6494e21ea73fa7ee769f85f57d5a3e6a08725eae1e38c755fc3517c9e6bc0b66";
const ACTOR: &str = "system:inventory";
/// O10: the manifests of signatures, attestations and Sigstore bundles are not checked themselves.
const SIGNATURE_MEDIA_PREFIXES: [&str; 4] = [
    "application/vnd.dev.cosign.",
    "application/vnd.dev.sigstore.",
    "application/vnd.dsse.envelope",
    "application/vnd.in-toto",
];
/// How long the Helm policy sync waits between tries while the database does not answer.
const SYNC_RETRY: Duration = Duration::from_secs(2);
/// Artifacts queued per insert after a policy change.
const BATCH: usize = 1000;

/// O10: registry images and OCI artifacts, except signature, attestation and bundle manifests.
pub fn in_scope(artifact_type: &str, media_type: Option<&str>) -> bool {
    let signature = media_type.is_some_and(|kind| {
        SIGNATURE_MEDIA_PREFIXES
            .iter()
            .any(|prefix| kind.starts_with(prefix))
    });
    matches!(artifact_type, "image" | "oci_artifact") && !signature
}

/// The signature settings and dependencies that `main.rs` builds once.
#[derive(Clone, Debug)]
pub struct Signatures {
    inventory: Inventory,
    cosign: PathBuf,
    /// `cosign version --json` at start; None when cosign did not answer (each check fails).
    cosign_version: Option<String>,
    trusted_root: Arc<str>,
    /// The Helm list; not empty: it is the policy, and Settings cannot change it.
    helm: Arc<Vec<Signer>>,
}

impl Signatures {
    /// Reads the Helm list and trusted root (Err refuses the start) and the cosign version.
    pub async fn from_env(inventory: Inventory, cosign: PathBuf) -> Result<Self, String> {
        let setting = |name| std::env::var(name).unwrap_or_default();
        let helm = signer::helm_signers(&setting(TRUSTED_SIGNERS_SETTING))
            .map_err(|reason| format!("{TRUSTED_SIGNERS_SETTING}: {reason}"))?;
        let root = setting(TRUSTED_ROOT_SETTING);
        let trusted_root = if root.trim().is_empty() {
            BUILT_IN_ROOT.to_owned()
        } else {
            let value = serde_json::from_str::<serde_json::Value>(&root)
                .map_err(|error| format!("{TRUSTED_ROOT_SETTING}: not JSON: {error}"))?;
            let media = value["mediaType"].as_str().unwrap_or_default();
            if !media.starts_with(TRUSTED_ROOT_MEDIA_TYPE) {
                return Err(format!(
                    "{TRUSTED_ROOT_SETTING}: not a Sigstore trusted root (mediaType {TRUSTED_ROOT_MEDIA_TYPE})"
                ));
            }
            root
        };
        let root_digest = hex::encode(Sha256::digest(trusted_root.as_bytes()));
        let cosign_version = version(&cosign).await;
        tracing::info!(cosign = %cosign.display(), cosign_version, helm_signers = helm.len(), trusted_root = root_digest, built_in_root = root_digest == BUILT_IN_ROOT_SHA256, "signature checks configured");
        Ok(Self {
            inventory,
            cosign,
            cosign_version,
            trusted_root: trusted_root.into(),
            helm: Arc::new(helm),
        })
    }

    /// No Helm list, the built-in root and no cosign: for tests that never run a check.
    #[cfg(test)]
    pub fn unconfigured(inventory: Inventory) -> Self {
        Self {
            inventory,
            cosign: PathBuf::from("cosign"),
            cosign_version: None,
            trusted_root: BUILT_IN_ROOT.into(),
            helm: Arc::default(),
        }
    }

    /// Makes the Helm list the policy, or withdraws a list that Helm no longer sets, retrying while
    /// the database does not answer. Spawned: the start never waits for the database (DW-185 review).
    pub async fn sync_helm(self, queue: Client) {
        let pool = self.inventory.store.pool();
        while let Err(error) = policy::sync_helm(pool, &queue, &self.helm).await {
            tracing::warn!(%error, "recording the Helm signature policy failed; trying again");
            tokio::time::sleep(SYNC_RETRY).await;
        }
    }
}

/// Removes the cosign run folders that a killed process left; call before the queue starts.
pub fn sweep_run_folders(temp: &std::path::Path) -> usize {
    tools::sweep(temp, cosign::RUN_FOLDER)
}

/// The pinned cosign's version (`gitVersion`), read once; None when it does not answer.
async fn version(cosign: &std::path::Path) -> Option<String> {
    let folder = tools::RunFolder::create(&std::env::temp_dir(), cosign::RUN_FOLDER).ok()?;
    let own = folder.path().display().to_string();
    let run = tools::run(tools::Invocation {
        program: cosign,
        args: vec!["version".to_owned(), "--json".to_owned()],
        env: vec![("HOME".to_owned(), own.clone()), ("TMPDIR".to_owned(), own)],
        timeout: Duration::from_secs(30),
        workdir: folder.path(),
    })
    .await;
    let read = run.map_err(|error| error.to_string()).and_then(|output| {
        let answer: serde_json::Value =
            serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
        answer["gitVersion"]
            .as_str()
            .filter(|version| !version.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "no gitVersion".to_owned())
    });
    read.map_err(|error| tracing::warn!(%error, "cosign did not report its version: signature checks fail until it does"))
        .ok()
}

/// Queues a check of `id` under the current policy when it is in scope and a signer is set; a
/// waiting check of it is due now. For discovery and Check again, in their transaction.
pub async fn enqueue(
    transaction: &mut Transaction<'static, Postgres>,
    queue: &Client,
    id: Uuid,
    artifact_type: &str,
    media_type: Option<&str>,
) -> Result<(), Error> {
    if !in_scope(artifact_type, media_type) {
        return Ok(());
    }
    let policy = policy::current(transaction).await?;
    if policy.signers.is_empty() {
        return Ok(());
    }
    let check = Check {
        artifact_id: id,
        policy_version: policy.version,
    };
    let job = queue.insert(check).tx(&mut *transaction).await?;
    let waiting = matches!(
        job.job.row.state,
        riverqueue::JobState::Retryable | riverqueue::JobState::Scheduled
    );
    if job.unique_skipped_as_duplicate && waiting {
        queue.jobs().retry(job.id()).tx(&mut *transaction).await?;
    }
    Ok(())
}

/// Queues a check of every artifact in scope under policy `version`; SBOMs and scans are untouched.
async fn enqueue_all(
    transaction: &mut Transaction<'static, Postgres>,
    queue: &Client,
    version: i64,
) -> Result<(), Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT a.id FROM inventory.artifacts a WHERE a.removed_at IS NULL \
         AND a.connection_id IS NOT NULL AND a.artifact_type IN ('image', 'oci_artifact') \
         AND NOT EXISTS (SELECT 1 FROM unnest($1::text[]) p \
         WHERE starts_with(coalesce(a.media_type, ''), p)) ORDER BY a.id",
    )
    .bind(SIGNATURE_MEDIA_PREFIXES)
    .fetch_all(&mut **transaction)
    .await?;
    for batch in ids.chunks(BATCH) {
        let jobs = batch.iter().map(|artifact_id| Check {
            artifact_id: *artifact_id,
            policy_version: version,
        });
        queue.insert_many(jobs).tx(&mut *transaction).await?;
    }
    tracing::info!(
        version,
        artifacts = ids.len(),
        "signature checks queued for a policy change"
    );
    Ok(())
}
