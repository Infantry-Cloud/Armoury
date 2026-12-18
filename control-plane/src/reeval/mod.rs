//! Re-evaluation capability: follows the current Grype DB; for each new version a run selects the
//! stored SBOMs that the DB delta touches, rescans them with `scan`'s job and, once they are done,
//! records "fleet evaluated against Grype DB vX", which the rest of the fleet reads (Story 4.2).

mod delta;
mod store;

use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::{blob, feeds, inventory::backoff, tools};
use store::Run;

/// How often the loop looks for a new DB and for a run whose selection is done.
const TICK: Duration = Duration::from_secs(30);
const ACTOR: &str = "system:reeval";
/// SQL: scan `sc` is on run `r`'s DB or a newer one (a rescan that a newer DB overtook counts as done).
pub(crate) const NOT_OLDER: &str = "(SELECT d.built FROM feeds.grype_databases d WHERE d.version = sc.db_version) \
     >= (SELECT d.built FROM feeds.grype_databases d WHERE d.version = r.version)";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("re-evaluation store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("job queue: {0}")]
    Queue(#[from] riverqueue::Error),
    #[error("Grype's DB diff: {0}")]
    Tool(#[from] tools::Error),
    #[error("copying a Grype DB for its diff: {0}")]
    Copy(std::io::Error),
    #[error("Grype's DB diff is not a diff document: {0}")]
    Json(#[from] serde_json::Error),
    #[error("object store: {0}")]
    Blob(#[from] blob::Error),
    #[error("feeds: {0}")]
    Feeds(#[from] feeds::Error),
}

#[derive(Clone, Debug)]
pub struct Reeval {
    pool: PgPool,
    blob: blob::Store,
    feeds: feeds::Feeds,
    queue: riverqueue::Client,
}

impl Reeval {
    pub fn new(
        pool: PgPool,
        blob: blob::Store,
        feeds: feeds::Feeds,
        queue: riverqueue::Client,
    ) -> Self {
        Self {
            pool,
            blob,
            feeds,
            queue,
        }
    }

    /// The loop: a tokio task, not a River job, since one diff took 17.6 min and River rescues a
    /// job after 26 min. A failed start waits a growing backoff; finishing runs every tick.
    pub async fn follow(self) {
        let mut failures = 0;
        let mut start_after = Instant::now();
        loop {
            self.finish_ready().await;
            if Instant::now() >= start_after {
                match self.start_new().await {
                    Ok(()) => failures = 0,
                    Err(error) => {
                        failures += 1;
                        let wait = backoff(failures).max(TICK);
                        start_after = Instant::now() + wait;
                        tracing::warn!(%error, retry_in = ?wait, "starting a re-evaluation failed");
                    }
                }
            }
            tokio::time::sleep(TICK).await;
        }
    }

    /// Finishes each waiting run whose selection is done; a failure is tried again next tick.
    async fn finish_ready(&self) {
        match store::finish_ready(&self.pool).await {
            Ok(finished) => {
                for run in finished {
                    tracing::info!(
                        version = run.version,
                        previous = run.previous_version,
                        mode = run.mode,
                        selected = run.selected,
                        not_reevaluated = run.not_reevaluated,
                        "fleet evaluated against the Grype DB"
                    );
                }
            }
            Err(error) => tracing::warn!(%error, "finishing a re-evaluation failed"),
        }
    }

    /// A run for a current DB without one: a delta from the previous DB folder, else a full run;
    /// nothing is recorded on a failure.
    async fn start_new(&self) -> Result<(), Error> {
        let (Some(current), previous) = self.feeds.latest_two()? else {
            return Ok(());
        };
        if store::has_run(&self.pool, &current.version).await? {
            return Ok(());
        }
        let (delta, diff_key) = match &previous {
            Some(previous) => {
                tracing::info!(
                    previous = previous.version,
                    current = current.version,
                    "computing the Grype DB delta"
                );
                let output = delta::diff(self.feeds.grype(), previous, &current).await?;
                let delta = delta::parse(&output)?;
                (Some(delta), Some(self.blob.put_content(output).await?))
            }
            None => (None, None),
        };
        // A run that became ready during the diff gets its entry before the new run supersedes it.
        self.finish_ready().await;
        let run = Run {
            version: &current.version,
            previous: previous
                .as_ref()
                .map(|db| db.version.as_str())
                .zip(delta.as_ref()),
            diff_key: diff_key.as_deref(),
        };
        if let Some(started) = store::start(&self.pool, &self.queue, &run).await? {
            tracing::info!(
                version = current.version,
                previous = run.previous.map(|(version, _)| version),
                keys = delta.as_ref().map(|delta| delta.keys.len()),
                ids = delta.as_ref().map(|delta| delta.ids.len()),
                selected = started.selected,
                superseded = ?started.superseded,
                "re-evaluation started"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
