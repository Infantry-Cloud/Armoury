//! The periodic re-enumeration: every interval, one enumeration job per connection, so a pushed
//! digest is found and a removed one marked without a trigger (FR9).

use std::time::Duration;

use riverqueue::{
    Job, JobArgs, WorkContext, WorkOutcome, Worker,
    database::begin_postgres,
    periodic::{IntervalSchedule, PeriodicJob, PeriodicJobOpts},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Error, Store, enumerate::Enumerate};
use crate::postgres::parse_timeout;

/// The interval without `ARMOURY_REENUMERATE_INTERVAL` (chart `control-plane.enumeration.interval`).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(15 * 60);
const INTERVAL_SETTING: &str = "ARMOURY_REENUMERATE_INTERVAL";

/// Enqueues an enumeration of every connection; one at a time while not finalised. One attempt:
/// the next tick is the retry, so a waiting retry never blocks the ticks.
#[derive(Clone, Debug, Deserialize, Serialize, JobArgs)]
#[river(
    kind = "inventory.reenumerate",
    queue = "inventory",
    max_attempts = 1,
    unique(by_state(available, pending, running, retryable, scheduled))
)]
pub struct Reenumerate {}

/// The interval setting, like `30s`, `15m` or `1h`; Err for zero or an unreadable value.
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
            format!("{INTERVAL_SETTING} {value:?} is not a positive time like 30s, 15m or 1h")
        })
}

/// The leader enqueues `Reenumerate` when it starts, so a restart never delays discovery, then
/// every `interval`.
pub fn periodic_job(interval: Duration) -> Result<PeriodicJob, riverqueue::Error> {
    Ok(PeriodicJob::with_options(
        IntervalSchedule::new(interval)?,
        || Reenumerate {},
        PeriodicJobOpts::new()
            .with_id("inventory.reenumerate")
            .with_run_on_start(true),
    ))
}

#[derive(Clone, Debug)]
pub struct Reenumerator {
    store: Store,
}

impl Reenumerator {
    pub fn new(store: Store) -> Self {
        Self { store }
    }
}

impl Worker<Reenumerate> for Reenumerator {
    type Error = Error;

    async fn work(&self, context: WorkContext, _: Job<Reenumerate>) -> Result<WorkOutcome, Error> {
        let queue = context.client().ok_or(Error::Detached)?;
        let pool = self.store.pool();
        let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM inventory.connections ORDER BY id")
            .fetch_all(pool)
            .await?;
        if ids.is_empty() {
            return Ok(WorkOutcome::Complete);
        }
        // A connection whose job waits, runs or retries is skipped as a duplicate: its backoff stays.
        let mut transaction = begin_postgres(pool).await?;
        let inserted = queue
            .insert_many(
                ids.into_iter()
                    .map(|connection_id| Enumerate { connection_id }),
            )
            .tx(&mut transaction)
            .await?;
        transaction.commit().await?;
        let skipped = inserted
            .iter()
            .filter(|each| each.unique_skipped_as_duplicate)
            .count();
        tracing::info!(
            enqueued = inserted.len() - skipped,
            skipped,
            "re-enumeration enqueued"
        );
        Ok(WorkOutcome::Complete)
    }
}

#[cfg(test)]
mod tests;
