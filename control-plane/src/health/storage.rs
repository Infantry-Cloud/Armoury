//! Storage health (`GET /api/v1/health`): ledger and history size, database volume headroom, the
//! month-partition runway (R9) and a failed ledger checkpoint.

use std::time::Duration;

use armoury_httpapi::models;
use k8s_openapi::api::core::v1::PersistentVolumeClaim;
use sqlx::PgPool;

use super::Error;
use crate::evidence::checkpoint::LastFailure;

const DEFAULT_WARN_PERCENT: f64 = 80.0;
/// The Kubernetes API may be closed by the egress policy; the report must not wait for it.
const VOLUME_TIMEOUT: Duration = Duration::from_secs(3);
pub const NO_BUDGET: &str = "no budget set — headroom unknown";
pub const NOT_READABLE: &str = "volume size not readable";
/// Sizes as the application login reads them; a partitioned table's size is its partitions' sum.
const SIZES: &str = "SELECT \
     (SELECT coalesce(sum(pg_total_relation_size(p.relid)), 0)::bigint FROM pg_partition_tree('evidence.ledger') p), \
     (SELECT coalesce(sum(pg_total_relation_size(p.relid)), 0)::bigint \
        FROM evidence.month_partitioned_tables() t JOIN pg_class c ON c.oid = t \
        CROSS JOIN LATERAL pg_partition_tree(t) p WHERE c.relname LIKE '%\\_history'), \
     pg_database_size(current_database())";
/// The month-partitioned tables whose partitions end within one month.
const SHORT_RUNWAY: &str = "SELECT parent::text FROM evidence.partition_runway() \
     WHERE covered_until < now() + interval '1 month' ORDER BY 1";

/// Where the capacity of the database comes from.
#[derive(Clone)]
pub enum Capacity {
    /// Bundled Postgres: the size of its PersistentVolumeClaim; no client when none could be built.
    /// ponytail: claim size minus `pg_database_size` ignores WAL and file-system overhead; upgrade
    /// path: a sidecar in the database Pod that reports `df`.
    Volume {
        claim: String,
        client: Option<kube::Client>,
    },
    /// External Postgres with `ARMOURY_DB_BUDGET`.
    Budget(i64),
    /// External Postgres without a budget: sizes only.
    Unknown,
}

impl std::fmt::Debug for Capacity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Volume { claim, client } => formatter
                .debug_struct("Volume")
                .field("claim", claim)
                .field("client", &client.is_some())
                .finish(),
            Self::Budget(bytes) => formatter.debug_tuple("Budget").field(bytes).finish(),
            Self::Unknown => formatter.write_str("Unknown"),
        }
    }
}

/// Storage settings from `ARMOURY_DB_VOLUME_CLAIM`, `ARMOURY_DB_BUDGET` and
/// `ARMOURY_DB_HEADROOM_WARN_PERCENT`.
#[derive(Clone, Debug)]
pub struct StorageConfig {
    pub volume_claim: Option<String>,
    pub budget: Option<i64>,
    pub warn_percent: f64,
}

impl StorageConfig {
    pub fn from_env() -> Result<Self, Error> {
        let budget = optional("ARMOURY_DB_BUDGET")
            .map(|value| {
                parse_quantity(&value).ok_or(Error::InvalidSetting {
                    name: "ARMOURY_DB_BUDGET",
                    value,
                })
            })
            .transpose()?;
        let warn_percent = match optional("ARMOURY_DB_HEADROOM_WARN_PERCENT") {
            None => DEFAULT_WARN_PERCENT,
            Some(value) => value
                .parse::<f64>()
                .ok()
                .filter(|percent| *percent > 0.0 && *percent <= 100.0)
                .ok_or(Error::InvalidSetting {
                    name: "ARMOURY_DB_HEADROOM_WARN_PERCENT",
                    value,
                })?,
        };
        Ok(Self {
            volume_claim: optional("ARMOURY_DB_VOLUME_CLAIM"),
            budget,
            warn_percent,
        })
    }
}

/// Reads the storage health; `main.rs` builds it with the shared pool and the capacity source.
#[derive(Clone, Debug)]
pub struct Storage {
    pool: PgPool,
    capacity: Capacity,
    warn_percent: f64,
    /// The last failed ledger checkpoint attempt, shown as the warning `checkpoint`.
    checkpoint: LastFailure,
}

impl Storage {
    pub fn new(
        pool: PgPool,
        capacity: Capacity,
        warn_percent: f64,
        checkpoint: LastFailure,
    ) -> Self {
        Self {
            pool,
            capacity,
            warn_percent,
            checkpoint,
        }
    }

    pub async fn report(&self) -> Result<models::StorageHealth, Error> {
        let (ledger, history, database): (i64, i64, i64) =
            sqlx::query_as(SIZES).fetch_one(&self.pool).await?;
        let short: Vec<String> = sqlx::query_scalar(SHORT_RUNWAY)
            .fetch_all(&self.pool)
            .await?;
        let (capacity, note) = match self.capacity().await {
            Ok(bytes) => (Some(bytes), None),
            Err(note) => (None, Some(note.to_owned())),
        };

        let mut warnings = Vec::new();
        let used_percent = capacity.map(|bytes| used_percent(database, bytes));
        if let Some(used) = used_percent.filter(|used| *used >= self.warn_percent) {
            warnings.push(models::HealthWarning::new(
                "headroom".to_owned(),
                format!(
                    "The database uses {used:.0} % of its capacity; the warning starts at {} %.",
                    self.warn_percent
                ),
            ));
        }
        if !short.is_empty() {
            warnings.push(models::HealthWarning::new(
                "partitions".to_owned(),
                format!(
                    "Less than one month of partitions remains for {}; the maintenance CronJob creates them.",
                    short.join(", ")
                ),
            ));
        }
        if let Some(failure) = self.checkpoint.get() {
            warnings.push(models::HealthWarning::new(
                "checkpoint".to_owned(),
                format!(
                    "The ledger checkpoint attempt at {} failed: {}. The previous checkpoint stays in force, and the job tries again.",
                    failure.at, failure.reason
                ),
            ));
        }
        let mut sizes = models::StorageSizes::new(ledger, history, database);
        sizes.capacity_bytes = capacity;
        sizes.used_percent = used_percent;
        sizes.note = note;
        let status = if warnings.is_empty() { "ok" } else { "warning" };
        Ok(models::StorageHealth::new(
            status.to_owned(),
            warnings,
            sizes,
        ))
    }

    /// The capacity in bytes, or the note that says why it is unknown.
    async fn capacity(&self) -> Result<i64, &'static str> {
        match &self.capacity {
            Capacity::Budget(bytes) => Ok(*bytes),
            Capacity::Unknown => Err(NO_BUDGET),
            Capacity::Volume { claim, client } => {
                let Some(client) = client else {
                    return Err(NOT_READABLE);
                };
                volume_size(client, claim).await.map_err(|reason| {
                    tracing::warn!(claim, reason, "the database volume size is not readable");
                    NOT_READABLE
                })
            }
        }
    }
}

/// The size of the claim: its bound capacity, else its request.
async fn volume_size(client: &kube::Client, claim: &str) -> Result<i64, String> {
    let claims: kube::Api<PersistentVolumeClaim> = kube::Api::default_namespaced(client.clone());
    let found = tokio::time::timeout(VOLUME_TIMEOUT, claims.get(claim))
        .await
        .map_err(|_| format!("no answer within {VOLUME_TIMEOUT:?}"))?
        .map_err(|error| error.to_string())?;
    let bound = found
        .status
        .and_then(|status| status.capacity)
        .and_then(|capacity| capacity.get("storage").cloned());
    let requested = || {
        found
            .spec
            .and_then(|spec| spec.resources)
            .and_then(|resources| resources.requests)
            .and_then(|requests| requests.get("storage").cloned())
    };
    let quantity = bound
        .or_else(requested)
        .ok_or_else(|| "the claim has no storage size".to_owned())?;
    parse_quantity(&quantity.0).ok_or_else(|| format!("unknown quantity {:?}", quantity.0))
}

fn used_percent(database: i64, capacity: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // NOTE: byte counts stay far below 2^52.
    let (database, capacity) = (database as f64, capacity as f64);
    if capacity <= 0.0 {
        return 100.0;
    }
    database * 100.0 / capacity
}

/// A Kubernetes quantity in bytes: `1073741824`, `64Gi`, `500M`, `1.5Ti` or `1e9`.
pub fn parse_quantity(text: &str) -> Option<i64> {
    let text = text.trim();
    let split = text
        .find(|character: char| !(character.is_ascii_digit() || character == '.'))
        .unwrap_or(text.len());
    let (number, suffix) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let factor: f64 = match suffix {
        "" => 1.0,
        "k" => 1e3,
        "M" => 1e6,
        "G" => 1e9,
        "T" => 1e12,
        "P" => 1e15,
        "E" => 1e18,
        "Ki" => 1024.0,
        "Mi" => 1024.0_f64.powi(2),
        "Gi" => 1024.0_f64.powi(3),
        "Ti" => 1024.0_f64.powi(4),
        "Pi" => 1024.0_f64.powi(5),
        "Ei" => 1024.0_f64.powi(6),
        exponent => 10.0_f64.powi(exponent.strip_prefix(['e', 'E'])?.parse().ok()?),
    };
    let bytes = (number * factor).round();
    #[allow(clippy::cast_possible_truncation)] // NOTE: checked against the i64 range first.
    (bytes.is_finite() && bytes > 0.0 && bytes < 9.2e18).then_some(bytes as i64)
}

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_bytes_or_a_kubernetes_quantity_and_anything_else_is_refused() {
        assert_eq!(parse_quantity("1073741824"), Some(1 << 30));
        assert_eq!(parse_quantity("64Gi"), Some(64 << 30));
        assert_eq!(parse_quantity("20Gi"), Some(20 << 30));
        assert_eq!(parse_quantity("1234Ki"), Some(1234 * 1024));
        assert_eq!(parse_quantity("1.5Ti"), Some(3 << 39));
        assert_eq!(parse_quantity("500M"), Some(500_000_000));
        assert_eq!(parse_quantity("1e9"), Some(1_000_000_000));
        // Helm renders a whole number from a values file in this form (chart-evidence.test.mjs).
        assert_eq!(parse_quantity("2.147483648e+11"), Some(200 << 30));
        for invalid in ["", "Gi", "64GB", "-1Gi", "0", "1.2.3", "100m", "1e"] {
            assert_eq!(parse_quantity(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn used_percent_is_the_database_share_of_the_capacity_and_full_without_one() {
        assert!((used_percent(25, 100) - 25.0).abs() < f64::EPSILON);
        assert!((used_percent(90 << 20, 100 << 20) - 90.0).abs() < 1e-9);
        assert!((used_percent(1, 0) - 100.0).abs() < f64::EPSILON);
    }
}
