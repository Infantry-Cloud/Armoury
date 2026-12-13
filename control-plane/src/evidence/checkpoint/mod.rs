//! Signed ledger checkpoints (Story 4.11, architecture.md Retention item 2): a periodic job signs
//! the chain head, appends it to the ledger and keeps it outside the database; restores are recorded.

pub mod outside;
mod restore;
mod run;
pub mod statement;

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use sqlx::PgPool;

use super::{Error, Fact, append};
use crate::{
    blob,
    inventory::backoff,
    postgres::interval_setting,
    signing::{Cosign, SigningKey, Trust},
};

pub use run::Outcome;
use statement::Statement;

pub const CHECKPOINT_SIGNED: &str = "ledger.checkpoint_signed";
const KEY_ADDED: &str = "signing.public_key_added";
const RESTORE_RECORDED: &str = "ledger.restore_recorded";
const ACTOR: &str = "system:checkpoint";
/// The verification reasons: spec-4-11-signed-ledger-checkpoints.md "Verification"; the sixth in
/// architecture.md, Retention item 2, "Build changes".
pub const UNTRUSTED_KEY: &str = "the checkpoint is not signed by a trusted key";
pub const MALFORMED: &str = "the checkpoint is malformed";
pub const CHAIN_DIFFERS: &str = "the chain does not match the signed checkpoint";
pub const ENDS_BEFORE: &str =
    "the ledger ends before the newest checkpoint kept outside the database";
pub const DIFFERS_OUTSIDE: &str =
    "the ledger differs from the newest checkpoint kept outside the database";
pub const OUTSIDE_UNVERIFIED: &str =
    "the newest checkpoint kept outside the database does not verify";
/// The interval without `ARMOURY_LEDGER_CHECKPOINT_INTERVAL` (chart `control-plane.evidence.checkpointInterval`).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(24 * 3600);
const INTERVAL_SETTING: &str = "ARMOURY_LEDGER_CHECKPOINT_INTERVAL";
/// One advisory lock key for the key entry, so two starts record one key once.
const KEY_ENTRY_LOCK: i64 = 0x6b65_795f_6164_6464;
/// The advisory lock key of the ledger chain that `evidence.append` takes ('evidence' as ASCII bytes).
const CHAIN_LOCK: i64 = 7_311_146_925_001_958_245;

/// What verification needs: cosign, the trusted public keys and the object store.
#[derive(Clone, Debug)]
pub struct Seal {
    pub cosign: Cosign,
    pub trust: Trust,
    pub store: blob::Store,
}

/// When and why the last checkpoint attempt failed; the health report reads it.
#[derive(Clone, Debug)]
pub struct Failure {
    pub at: jiff::Timestamp,
    pub reason: String,
}

/// The failure of the last attempt, shared with the health report; None after a success.
#[derive(Clone, Debug, Default)]
pub struct LastFailure(Arc<Mutex<Option<Failure>>>);

impl LastFailure {
    pub fn get(&self) -> Option<Failure> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, failure: Option<Failure>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = failure;
    }
}

/// The checkpoint job: `main.rs` builds it with the shared pool and the loaded key.
#[derive(Clone, Debug)]
pub struct Checkpoints {
    pool: PgPool,
    seal: Seal,
    key: SigningKey,
    failure: LastFailure,
}

/// The interval setting, like `30s`, `15m` or `24h`; Err for zero or an unreadable value.
pub fn interval_from_env() -> Result<Duration, String> {
    interval(std::env::var(INTERVAL_SETTING).ok().as_deref())
}

fn interval(setting: Option<&str>) -> Result<Duration, String> {
    interval_setting(
        INTERVAL_SETTING,
        setting,
        DEFAULT_INTERVAL,
        "30s, 15m or 24h",
    )
}

impl Checkpoints {
    pub fn new(pool: PgPool, seal: Seal, key: SigningKey, failure: LastFailure) -> Self {
        Self {
            pool,
            seal,
            key,
            failure,
        }
    }

    /// Records the key, then runs at the latest checkpoint plus `interval` (at once when none or
    /// overdue) and every `interval` after; a failure retries at `min(backoff, interval)`.
    pub async fn every(self, interval: Duration) {
        let mut failures = 0;
        while let Err(error) = self.ensure_key_entry().await {
            failures += 1;
            tracing::warn!(%error, "recording the signing public key failed; trying again");
            self.failure.set(Some(Failure {
                at: jiff::Timestamp::now(),
                reason: error.to_string(),
            }));
            tokio::time::sleep(backoff(failures).min(interval)).await;
        }
        self.failure.set(None);
        let mut wait = self.first_wait(interval).await;
        failures = 0;
        loop {
            tokio::time::sleep(wait).await;
            wait = match self.run_reported().await {
                Ok(_) => {
                    failures = 0;
                    interval
                }
                Err(_) => {
                    failures += 1;
                    backoff(failures).min(interval)
                }
            };
        }
    }

    /// One run, reported as the health signal: a failure is kept and logged, a success clears it.
    pub async fn run_reported(&self) -> Result<Outcome, Error> {
        let result = self.run().await;
        self.report(&result);
        result
    }

    fn report(&self, result: &Result<Outcome, Error>) {
        match result {
            Ok(outcome) => {
                self.failure.set(None);
                tracing::info!(?outcome, "ledger checkpoint job ran");
            }
            Err(error) => {
                tracing::warn!(%error, "the ledger checkpoint failed; the previous checkpoint stays in force");
                self.failure.set(Some(Failure {
                    at: jiff::Timestamp::now(),
                    reason: error.to_string(),
                }));
            }
        }
    }

    /// The time until the latest checkpoint's `made_at` plus `interval`, by the database clock;
    /// zero when its two objects are not listed outside, so the run writes them now.
    async fn first_wait(&self, interval: Duration) -> Duration {
        let latest: Result<Option<LatestDue>, sqlx::Error> = sqlx::query_as(
            "SELECT payload->>'statement', extract(epoch FROM ((payload->>'statement')::jsonb->>'made_at')::timestamptz \
             + make_interval(secs => $2) - clock_timestamp())::float8 FROM evidence.ledger \
             WHERE entry_type = $1 ORDER BY seq DESC LIMIT 1",
        )
        .bind(CHECKPOINT_SIGNED)
        .bind(interval.as_secs_f64())
        .fetch_optional(&self.pool)
        .await;
        let (statement, seconds) = match latest {
            Ok(Some(latest)) => latest,
            Ok(None) => return Duration::ZERO,
            Err(error) => {
                tracing::warn!(%error, "reading the latest checkpoint time failed; checking now");
                return Duration::ZERO;
            }
        };
        let Some(statement) = statement.as_deref().and_then(Statement::parse) else {
            return Duration::ZERO;
        };
        // A store error also runs now: the run reports it as the health signal.
        match self.seal.store.list_keys(statement::OUTSIDE).await {
            Ok(keys) if outside::holds(&keys, &statement) => wait_until_due(seconds, interval),
            _ => Duration::ZERO,
        }
    }

    /// Appends `signing.public_key_added` for the key in use when the ledger has no entry for it.
    async fn ensure_key_entry(&self) -> Result<(), Error> {
        let public = self.key.public();
        let subject = format!("key:{}", public.fingerprint);
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(KEY_ENTRY_LOCK)
            .execute(&mut *transaction)
            .await?;
        let recorded: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM evidence.ledger WHERE entry_type = $1 AND subject = $2)",
        )
        .bind(KEY_ADDED)
        .bind(&subject)
        .fetch_one(&mut *transaction)
        .await?;
        if !recorded {
            let fact = Fact {
                entry_type: KEY_ADDED,
                subject,
                payload: serde_json::json!({
                    "public_key": public.pem,
                    "fingerprint": public.fingerprint,
                    "mode": "key",
                }),
                payload_digest: None,
                tool_versions: serde_json::json!({}),
                actor: ACTOR,
            };
            append(&mut transaction, &fact).await?;
            tracing::info!(
                fingerprint = public.fingerprint,
                "signing public key recorded"
            );
        }
        transaction.commit().await?;
        Ok(())
    }
}

/// The latest checkpoint's statement text and the seconds until the next one is due.
type LatestDue = (Option<String>, Option<f64>);

/// The wait for a checkpoint due in `seconds` (negative: overdue), never longer than one interval.
fn wait_until_due(seconds: Option<f64>, interval: Duration) -> Duration {
    seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .unwrap_or_default()
        .min(interval)
}

#[cfg(test)]
mod tests;
