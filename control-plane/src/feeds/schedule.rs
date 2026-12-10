//! The update schedule (connected mode only): an update at start, then one each interval; a failed
//! update keeps the current DB, is reported, and retries sooner.

use std::time::Duration;

use super::{Feeds, Source, UpdateFailure, update::Outcome};
use crate::{inventory::backoff, postgres::parse_timeout};

/// The interval without `ARMOURY_FEEDS_UPDATE_INTERVAL` (chart `control-plane.feeds.updateInterval`).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(6 * 3600);
const INTERVAL_SETTING: &str = "ARMOURY_FEEDS_UPDATE_INTERVAL";

/// The interval setting, like `30s`, `15m` or `6h`; Err for zero or an unreadable value.
pub fn interval_from_env() -> Result<Duration, String> {
    interval(std::env::var(INTERVAL_SETTING).ok().as_deref())
}

fn interval(setting: Option<&str>) -> Result<Duration, String> {
    let Some(value) = setting else {
        return Ok(DEFAULT_INTERVAL);
    };
    // `parse_timeout` reads a bare number as seconds; the documented form always has a unit.
    let has_unit = value.trim().ends_with(['s', 'm', 'h']);
    parse_timeout(value)
        .filter(|interval| has_unit && !interval.is_zero())
        .ok_or_else(|| {
            format!("{INTERVAL_SETTING} {value:?} is not a positive time like 30s, 15m or 6h")
        })
}

impl Feeds {
    /// Updates at start, then every `interval`; after a failure, again at `min(backoff, interval)`.
    pub async fn update_every(self, source: Source, interval: Duration) {
        let mut failures = 0;
        loop {
            let wait = match self.update(&source).await {
                Ok(outcome) => {
                    failures = 0;
                    self.set_failure(None);
                    match outcome {
                        Outcome::Activated { version, checksum } => {
                            tracing::info!(version, checksum, "Grype DB activated");
                        }
                        Outcome::Current(listed) => {
                            let current = self.current().ok().flatten().map(|db| db.version);
                            tracing::info!(listed, current, "Grype DB is current");
                        }
                    }
                    interval
                }
                Err(error) => {
                    failures += 1;
                    let wait = backoff(failures).min(interval);
                    let current = self.current().ok().flatten().map(|db| db.version);
                    tracing::warn!(%error, retry_in = ?wait, current, "updating the Grype DB failed");
                    self.set_failure(Some(UpdateFailure {
                        at: jiff::Timestamp::now(),
                        reason: error.to_string(),
                    }));
                    wait
                }
            };
            tokio::time::sleep(wait).await;
        }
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
