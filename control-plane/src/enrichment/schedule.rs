//! The enrichment schedule (connected mode only): each source is checked at start, then each interval;
//! a failed check keeps the current snapshot, is reported, and that source retries sooner.

use std::time::Duration;

use jiff::Timestamp;

use super::{Enrichment, Feed, OsvMode, Source, update::Outcome};
use crate::{feeds::UpdateFailure, inventory::backoff, postgres::interval_setting};

/// The interval without `ARMOURY_ENRICHMENT_UPDATE_INTERVAL` (chart `control-plane.enrichment.updateInterval`).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(6 * 3600);
const INTERVAL_SETTING: &str = "ARMOURY_ENRICHMENT_UPDATE_INTERVAL";

impl Source {
    /// The enrichment URLs (the `ARMOURY_TEST_*_URL` variables exist for tests only) and their HTTP
    /// client; direct, as the Grype DB listing.
    pub fn from_env(osv_mode: OsvMode) -> Result<Self, String> {
        let url = |name: &str, default: &str| -> Result<reqwest::Url, String> {
            let set = std::env::var(name).ok().filter(|value| !value.is_empty());
            if let Some(value) = &set {
                tracing::warn!(
                    variable = name,
                    url = value,
                    "a test-only enrichment URL is set"
                );
            }
            let value = set.unwrap_or_else(|| default.to_owned());
            reqwest::Url::parse(&value).map_err(|error| format!("{name} {value:?}: {error}"))
        };
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .no_proxy()
            .build()
            .map_err(|error| format!("enrichment HTTP client: {error}"))?;
        Ok(Self {
            http,
            kev: url("ARMOURY_TEST_KEV_URL", super::KEV_URL)?,
            epss: url("ARMOURY_TEST_EPSS_URL", super::EPSS_URL)?,
            cve_list: url("ARMOURY_TEST_CVE_LIST_URL", super::CVE_LIST_URL)?,
            osv_api: url("ARMOURY_TEST_OSV_API_URL", super::OSV_API_URL)?,
            osv_all: url("ARMOURY_TEST_OSV_ALL_URL", super::OSV_ALL_URL)?,
            osv_mode,
            scratch: std::env::temp_dir(),
        })
    }
}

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

const OSV_MODE_SETTING: &str = "ARMOURY_OSV_MODE";

/// `ARMOURY_OSV_MODE` (chart `control-plane.enrichment.osv.mode`): `fleet` (also when unset) or `full`.
pub fn osv_mode_from_env() -> Result<OsvMode, String> {
    osv_mode(std::env::var(OSV_MODE_SETTING).ok().as_deref())
}

fn osv_mode(setting: Option<&str>) -> Result<OsvMode, String> {
    match setting.map(str::trim) {
        None | Some("" | "fleet") => Ok(OsvMode::Fleet),
        Some("full") => Ok(OsvMode::Full),
        Some(other) => Err(format!(
            "{OSV_MODE_SETTING} must be fleet or full, got {other:?}"
        )),
    }
}

impl Enrichment {
    /// Follows each source on its own: a failing or slow source never delays another.
    pub async fn update_every(self, source: Source, interval: Duration) {
        tokio::join!(
            self.follow(&source, Feed::Kev, interval),
            self.follow(&source, Feed::Epss, interval),
            self.follow(&source, Feed::CveList, interval),
            self.follow(&source, Feed::Osv, interval)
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
        Outcome::Unchanged(detail) => {
            tracing::info!(feed, detail, "enrichment snapshot is current");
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

    #[test]
    fn the_osv_mode_is_fleet_unless_full_and_nothing_else() {
        assert_eq!(osv_mode(None), Ok(OsvMode::Fleet));
        assert_eq!(osv_mode(Some("")), Ok(OsvMode::Fleet));
        assert_eq!(osv_mode(Some("fleet")), Ok(OsvMode::Fleet));
        assert_eq!(osv_mode(Some("full")), Ok(OsvMode::Full));
        assert!(osv_mode(Some("mirror")).is_err());
    }
}
