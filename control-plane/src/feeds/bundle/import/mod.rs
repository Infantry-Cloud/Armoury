//! Story 4.6: the offline bundle import. One import at a time, streamed into a run folder in the
//! scratch dir, verified against the trusted keys, refused unless newer, then activated in one step.

mod activate;
mod api;
mod cve_list;
mod plan;
mod trust;

pub use api::take_over;
pub use trust::TrustedKeys;

use std::{path::PathBuf, sync::Arc};

use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::{Mutex, OwnedMutexGuard};

use super::verify::{Failure, verify_into};
use crate::{
    enrichment::{self, Enrichment},
    evidence::Person,
    feeds::{Check, Feeds, UpdateFailure},
    signing::Cosign,
    tools::{self, RunFolder},
};

/// The largest bundle an import takes (`all.zip` alone is about 3.3 GB).
pub const CAP: u64 = 8 << 30;
pub const NOT_NEWER: &str = "This bundle is not newer than the active feeds";
const RUN_FOLDER: &str = "armoury-feed-import-";
const ENRICHED: [enrichment::Feed; 5] = [
    enrichment::Feed::Kev,
    enrichment::Feed::Epss,
    enrichment::Feed::CveList,
    enrichment::Feed::Osv,
    enrichment::Feed::EndOfLife,
];

/// What became of one component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Activated,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Component {
    pub name: String,
    pub version: String,
    pub outcome: Outcome,
}

/// The answer of a successful import (`FeedBundleImport`).
#[derive(Debug, Serialize)]
pub struct Imported {
    pub manifest_digest: String,
    pub created_at: String,
    pub components: Vec<Component>,
}

/// Why an import wrote nothing.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The bundle: unsigned, untrusted, corrupt, partial or not valid; the reason names it.
    Rejected(String),
    /// No component is newer, or one is older than the active one: the names of each kind.
    NotNewer {
        older: Vec<String>,
        unchanged: Vec<String>,
    },
    /// The check or the activation could not run (cosign, I/O, the database).
    Failed(String),
}

impl From<Failure> for Refusal {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Rejected(reason) => Self::Rejected(reason),
            Failure::Unchecked(reason) => Self::Failed(reason),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Importer {
    feeds: Feeds,
    enrichment: Enrichment,
    cosign: PathBuf,
    scratch: PathBuf,
    keys: TrustedKeys,
    running: Arc<Mutex<()>>,
}

/// The one running import: its lock and its run folder, both released on drop.
pub struct Running {
    _lock: OwnedMutexGuard<()>,
    pub folder: RunFolder,
}

/// What an import's result does to each feed's failure state.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mark<'a> {
    Clear,
    Stale(&'a str),
    Keep,
}

/// A success clears the failure state, a rejection or failure sets its reason; a not-newer refusal is no failure.
pub(super) fn failure_of(result: &Result<Imported, Refusal>) -> Mark<'_> {
    match result {
        Ok(_) => Mark::Clear,
        Err(Refusal::Rejected(reason) | Refusal::Failed(reason)) => Mark::Stale(reason),
        Err(Refusal::NotNewer { .. }) => Mark::Keep,
    }
}

/// Why an import could not start.
pub enum Busy {
    Running,
    Folder(tools::Error),
}

impl Importer {
    /// The importer of `serve`: the trusted keys of the chart value (Err names the setting), the
    /// image's cosign, and the scratch dir without an earlier run's folders.
    pub fn from_env(feeds: Feeds, enrichment: Enrichment) -> Result<Self, String> {
        let keys = TrustedKeys::from_env()?;
        let scratch = std::env::temp_dir();
        tools::sweep(&scratch, RUN_FOLDER);
        tracing::info!(trusted_keys = keys.len(), "feed bundle import configured");
        Ok(Self {
            feeds,
            enrichment,
            cosign: tools::program_from_env("cosign", "ARMOURY_TEST_COSIGN"),
            scratch,
            keys,
            running: Arc::default(),
        })
    }

    /// Takes the one import slot and its run folder in the scratch dir.
    /// ponytail: the import runs inside the request; a job with status polling is the upgrade path.
    pub fn begin(&self) -> Result<Running, Busy> {
        let lock = Arc::clone(&self.running)
            .try_lock_owned()
            .map_err(|_| Busy::Running)?;
        let folder = RunFolder::create(&self.scratch, RUN_FOLDER).map_err(Busy::Folder)?;
        Ok(Running {
            _lock: lock,
            folder,
        })
    }

    /// Verifies and activates the uploaded `bundle.tar` of `running` for `person`; a
    /// rejection or failure marks every feed stale with its reason, a success clears them.
    pub async fn import(&self, running: &Running, person: &Person) -> Result<Imported, Refusal> {
        let result = self.run(running, person).await;
        match failure_of(&result) {
            Mark::Clear => self.mark(None),
            Mark::Stale(reason) => {
                tracing::warn!(
                    reason,
                    "the feed bundle import was refused; the active feeds stay"
                );
                self.mark(Some(reason));
            }
            Mark::Keep => {}
        }
        result
    }

    async fn run(&self, running: &Running, person: &Person) -> Result<Imported, Refusal> {
        let root = running.folder.path();
        let cosign = Cosign {
            program: self.cosign.clone(),
            scratch: root.to_path_buf(),
        };
        let extracted = root.join("bundle");
        std::fs::create_dir(&extracted).map_err(|error| Refusal::Failed(error.to_string()))?;
        let bundle = root.join(api::UPLOAD);
        let verified = verify_into(&cosign, &self.keys, &bundle, &extracted).await?;
        // The upload is verified and extracted, so its bytes are not needed twice on the disk.
        let _ = std::fs::remove_file(&bundle);
        let changes = plan::changes(&self.feeds, &verified.manifest, &extracted).await?;
        let prepared =
            activate::prepare(&self.feeds, &verified.manifest, &changes, &extracted).await?;
        activate::activate(&self.feeds, &verified, prepared, person).await
    }

    /// Each feed's failure state: the six feeds and, through the DB's, the bundle entry; the
    /// bundle's own check keeps the last success and the newest failure for Settings → Sources.
    fn mark(&self, reason: Option<&str>) {
        let now = Timestamp::now();
        let failure = reason.map(|reason| UpdateFailure {
            at: now,
            reason: reason.to_owned(),
        });
        let mark = |check: &mut Check| match &failure {
            Some(failure) => check.fail(failure.clone()),
            None => check.failure = None,
        };
        self.feeds.set_check(mark);
        self.feeds.set_bundle_check(|check| {
            mark(check);
            if failure.is_none() {
                check.succeeded_at = Some(now);
            }
        });
        for feed in ENRICHED {
            self.enrichment.set_check(feed, mark);
        }
    }
}

#[cfg(test)]
mod tests;
