//! The enrichment schedule (connected mode only): each source is checked at start, then each interval;
//! a failed check keeps the current snapshot, is reported, and that source retries sooner.

use std::time::Duration;

use jiff::Timestamp;

use super::{Enrichment, Feed, Source, update::Outcome};
use crate::{feeds::UpdateFailure, inventory::backoff, postgres::interval_setting};

/// The interval without `ARMOURY_ENRICHMENT_UPDATE_INTERVAL` (chart `control-plane.enrichment.updateInterval`).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(6 * 3600);
const INTERVAL_SETTING: &str = "ARMOURY_ENRICHMENT_UPDATE_INTERVAL";

/// The interval setting, like `30s`, `15m` or `6h`; Err for zero or an unreadable value.
pub fn interval_from_env() -> Result<Duration, String> {
    interval(std::env::var(INTERVAL_SETTING).ok().as_deref())
}

fn interval(setting: Option<&str>) -> Result<Duration, String> {
    interval_setting(
        INTERVAL_SETTING,
        setting,
        DEFAULT_INTERVAL,
        "30s, 15m or 6h",
    )
}

impl Enrichment {
    /// Follows KEV and EPSS, each on its own: a failing source never delays the other.
    pub async fn update_every(self, source: Source, interval: Duration) {
        tokio::join!(
            self.follow(&source, Feed::Kev, interval),
            self.follow(&source, Feed::Epss, interval)
        );
    }

    /// Checks `feed` at start, then every `interval`; after a failure, again at `min(backoff, interval)`.
    async fn follow(&self, source: &Source, feed: Feed, interval: Duration) {
        let name = feed.name();
        let mut failures = 0;
        loop {
            let wait = match self.update(source, feed).await {
                Ok(outcome) => {
                    failures = 0;
                    // A document older than the current snapshot does not confirm it, so its age stands.
                    let confirmed = !matches!(outcome, Outcome::NotNewer(_));
                    self.set_check(feed, |check| {
                        if confirmed {
                            check.succeeded_at = Some(Timestamp::now());
                        }
                        check.failure = None;
                    });
                    log(name, outcome);
                    interval
                }
                Err(error) => {
                    failures += 1;
                    let wait = backoff(failures).min(interval);
                    tracing::warn!(feed = name, %error, retry_in = ?wait, "updating the enrichment snapshot failed; the current one stays");
                    self.set_check(feed, |check| {
                        check.failure = Some(UpdateFailure {
                            at: Timestamp::now(),
                            reason: error.to_string(),
                        });
                    });
                    wait
                }
            };
            tokio::time::sleep(wait).await;
        }
    }
}

fn log(feed: &str, outcome: Outcome) {
    match outcome {
        Outcome::Activated {
            id,
            version,
            entries,
        } => tracing::info!(feed, id, version, entries, "enrichment snapshot activated"),
        Outcome::Unchanged(checksum) => {
            tracing::info!(feed, checksum, "enrichment snapshot is current");
        }
        Outcome::NotNewer(version) => tracing::info!(
            feed,
            version,
            "the enrichment document is not newer than the current snapshot; it stays"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interval_needs_a_unit_and_is_never_zero() {
        assert_eq!(interval(None).unwrap(), DEFAULT_INTERVAL);
        assert_eq!(interval(Some("2s")).unwrap(), Duration::from_secs(2));
        assert_eq!(interval(Some("6h")).unwrap(), DEFAULT_INTERVAL);
        for refused in ["0s", "6", "soon", ""] {
            assert!(interval(Some(refused)).is_err(), "{refused}");
        }
    }
}
