//! The software reads: one page or one artifact in scope (state as posture decides it), and the
//! open SBOM and scan jobs of a page; times in Unix microseconds.

use std::time::Duration;

use sqlx::{AssertSqlSafe, PgConnection};
use uuid::Uuid;

use super::deployment::{COLUMNS, joined, runtime};
use crate::{inventory::Error, posture::SCOPE};

pub(super) const MICROS: &str = "* 1000000)::bigint";

/// The version of artifact `a`: the package version, else the lowest tag, else the short digest, so
/// the sort key is never NULL.
pub const VERSION: &str = "coalesce(a.version, (SELECT min(tag) FROM unnest(a.tags) AS tag), \
     substr(split_part(a.digest, ':', 2), 1, 12))";

/// The artifacts in scope with their list fields and runtime.
fn listed(stale_after: Duration) -> String {
    format!(
        "{SCOPE}, {}, listed AS (SELECT s.id, a.repository AS name, {VERSION} AS version, a.artifact_type, c.kind, c.id AS connection_id, c.url, s.state, \
         sb.package_count, {COLUMNS} FROM scope s JOIN inventory.artifacts a ON a.id = s.id \
         JOIN inventory.connections c ON c.id = s.connection_id \
         LEFT JOIN inventory.sboms sb ON sb.artifact_id = s.id AND sb.status = 'done' {}) ",
        runtime(stale_after),
        joined(),
    )
}

/// The distinct issues (key ID and package version) among the findings of the artifact `l`.
const ISSUES: &str = "(SELECT count(*) FROM (SELECT DISTINCT vulnerability_id, package_type, \
     package_name, package_version FROM scan.findings f WHERE f.artifact_id = l.id) i) AS issues";

/// One piece of software as the list reads it; `issues` counts whatever findings it has.
#[derive(Debug, sqlx::FromRow)]
pub struct Row {
    pub id: Uuid,
    pub name: String,
    pub version: String,
    pub artifact_type: String,
    pub kind: String,
    pub connection_id: Uuid,
    pub url: String,
    pub state: String,
    pub package_count: Option<i32>,
    pub issues: i64,
    pub copies: i64,
    pub clusters: i64,
    pub cluster: Option<String>,
    pub last_end_us: Option<i64>,
    pub deployed: bool,
    /// With copies in a stale or disconnected cluster: the earliest of their last heartbeats.
    pub as_of_us: Option<i64>,
}

/// Where a page starts: the sort key of the last row of the previous page.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct After {
    pub deployed: bool,
    pub name: String,
    pub version: String,
    pub id: Uuid,
}

/// The software in scope, and how much of it is deployed.
#[derive(Debug, sqlx::FromRow)]
pub struct Counts {
    pub total: i64,
    pub deployed: i64,
}

/// One page after `after` (the first without one), deployed first, and the counts in scope.
/// ponytail: the computed version sorts every row in scope per page; an expression index or a
/// stored sort key is the upgrade if Story 2.13 misses the artifact list p95.
pub async fn page(
    connection: &mut PgConnection,
    after: Option<&After>,
    limit: i64,
    stale_after: Duration,
) -> Result<(Vec<Row>, Counts), Error> {
    let counts = format!(
        "{SCOPE}, {}SELECT count(*) AS total, count(*) FILTER (WHERE r.copies > 0) AS deployed \
         FROM scope s JOIN inventory.artifacts a ON a.id = s.id {}",
        runtime(stale_after),
        joined()
    );
    let counts = sqlx::query_as(AssertSqlSafe(counts))
        .fetch_one(&mut *connection)
        .await?;
    let statement = format!(
        "{}, page AS (SELECT * FROM listed WHERE $1::text IS NULL \
         OR (NOT deployed, name, version, id) > (NOT $5, $1, $2, $3) \
         ORDER BY deployed DESC, name, version, id LIMIT $4) \
         SELECT l.*, {ISSUES} FROM page l ORDER BY l.deployed DESC, l.name, l.version, l.id",
        listed(stale_after)
    );
    let rows = sqlx::query_as(AssertSqlSafe(statement))
        .bind(after.map(|after| after.name.as_str()))
        .bind(after.map(|after| after.version.as_str()))
        .bind(after.map(|after| after.id))
        .bind(limit)
        .bind(after.map(|after| after.deployed))
        .fetch_all(connection)
        .await?;
    Ok((rows, counts))
}

/// What the detail adds to the list fields: the fingerprint, the SBOM and scan rows with the
/// effective evaluation (Story 4.2), the DB, the connection's last enumeration and the database's `now()`.
#[derive(Debug, sqlx::FromRow)]
pub struct Detail {
    #[sqlx(flatten)]
    pub row: Row,
    pub digest: String,
    pub tags: Vec<String>,
    pub now_us: i64,
    pub last_success_us: Option<i64>,
    pub sbom_status: Option<String>,
    pub syft_version: Option<String>,
    pub generated_us: Option<i64>,
    pub built_us: Option<i64>,
    pub direct_count: Option<i32>,
    pub caveats: Option<Vec<String>>,
    pub sbom_reason: Option<String>,
    pub sbom_failed_us: Option<i64>,
    pub scan_status: Option<String>,
    pub grype_version: Option<String>,
    pub db_version: Option<String>,
    pub evaluated_us: Option<i64>,
    pub db_activated_us: Option<i64>,
    pub scan_reason: Option<String>,
    pub scan_failed_us: Option<i64>,
}

/// One artifact in scope; None outside it.
pub async fn detail(
    connection: &mut PgConnection,
    id: Uuid,
    stale_after: Duration,
) -> Result<Option<Detail>, Error> {
    let micros = |column: &str| format!("floor(extract(epoch FROM {column}) {MICROS}");
    let statement = format!(
        "{}SELECT l.*, {ISSUES}, a.digest, a.tags, {} AS now_us, {} AS last_success_us, \
         sb.status AS sbom_status, sb.syft_version, {} AS generated_us, {} AS built_us, \
         sb.direct_count, sb.caveats, sb.failure_reason AS sbom_reason, {} AS sbom_failed_us, \
         sc.status AS scan_status, sc.grype_version, ev.db_version, {} AS evaluated_us, \
         {} AS db_activated_us, sc.failure_reason AS scan_reason, {} AS scan_failed_us \
         FROM listed l JOIN inventory.artifacts a ON a.id = l.id \
         JOIN inventory.connections c ON c.id = l.connection_id \
         LEFT JOIN inventory.sboms sb ON sb.artifact_id = l.id \
         LEFT JOIN scan.scans sc ON sc.artifact_id = l.id \
         LEFT JOIN scan.evaluations ev ON ev.artifact_id = l.id \
         LEFT JOIN feeds.grype_databases d ON d.version = ev.db_version WHERE l.id = $1",
        listed(stale_after),
        micros("now()"),
        micros("c.last_success_at"),
        micros("sb.generated_at"),
        micros("sb.built_at"),
        micros("sb.failed_at"),
        micros("ev.evaluated_at"),
        micros("d.activated_at"),
        micros("sc.failed_at"),
    );
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .bind(id)
        .fetch_optional(connection)
        .await?)
}

/// One open SBOM or scan job of an artifact, with River's last recorded error (`at` as RFC 3339).
#[derive(Debug, sqlx::FromRow)]
pub struct Job {
    pub artifact_id: String,
    pub kind: String,
    pub state: String,
    pub attempt: i64,
    pub scheduled_us: i64,
    pub last_error: Option<String>,
    pub errored_at: Option<String>,
}

pub const SBOM_JOB: &str = "inventory.sbom";
pub const SCAN_JOB: &str = "scan.artifact";

/// The open SBOM and scan jobs of `ids`, in one query per page.
pub async fn jobs(connection: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Job>, Error> {
    let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    let statement = format!(
        "SELECT args->>'artifact_id' AS artifact_id, kind, state::text AS state, \
         attempt::int8 AS attempt, floor(extract(epoch FROM scheduled_at) {MICROS} AS scheduled_us, \
         errors[array_length(errors, 1)]->>'error' AS last_error, \
         errors[array_length(errors, 1)]->>'at' AS errored_at FROM river.river_job WHERE kind IN ('{SBOM_JOB}', '{SCAN_JOB}') \
         AND state IN ('available', 'pending', 'scheduled', 'running', 'retryable') \
         AND args->>'artifact_id' = ANY($1)"
    );
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .bind(ids)
        .fetch_all(connection)
        .await?)
}

/// True when the artifact is present under a connection (the Story 2.9 scope).
pub async fn in_scope(connection: &mut PgConnection, id: Uuid) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM inventory.artifacts WHERE id = $1 \
         AND removed_at IS NULL AND connection_id IS NOT NULL)",
    )
    .bind(id)
    .fetch_one(connection)
    .await?)
}
