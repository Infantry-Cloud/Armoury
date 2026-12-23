//! Re-evaluation capability: follows the current Grype DB; for each new version a run rescans every
//! stored SBOM with `scan`'s job and, once they are done, records "fleet evaluated against Grype DB
//! vX" (Stories 4.2, 4.15). The DB delta of Story 4.2 has no caller until Story 4.15 T8 removes it.

mod delta;
mod store;

use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::{feeds, inventory::backoff, tools};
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
    #[error("feeds: {0}")]
    Feeds(#[from] feeds::Error),
}

#[derive(Clone, Debug)]
pub struct Reeval {
    pool: PgPool,
    feeds: feeds::Feeds,
    queue: riverqueue::Client,
}

impl Reeval {
    pub fn new(pool: PgPool, feeds: feeds::Feeds, queue: riverqueue::Client) -> Self {
        Self { pool, feeds, queue }
    }

    /// The loop; a failed start waits a growing backoff, finishing runs every tick.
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

    /// A full run for a current DB without one; nothing is recorded on a failure.
    async fn start_new(&self) -> Result<(), Error> {
        let Some(current) = self.feeds.current()? else {
            return Ok(());
        };
        if store::has_run(&self.pool, &current.version).await? {
            return Ok(());
        }
        let run = Run {
            version: &current.version,
            previous: None,
            diff_key: None,
        };
        if let Some(started) = store::start(&self.pool, &self.queue, &run).await? {
            tracing::info!(
                version = current.version,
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
