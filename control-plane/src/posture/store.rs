//! The posture reads: one counting query per part, in one read-only snapshot, times in Unix microseconds.

use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use uuid::Uuid;

use super::{Error, runtime, trend};
use crate::reeval::NOT_OLDER;

/// In scope: present (`removed_at` NULL) under a connection (DW-92); one state each, first match wins.
/// The DB version and evaluation time are effective: after a re-evaluation run, unaffected software
/// reads the run's (`scan.evaluations`, Story 4.2).
pub(crate) const SCOPE: &str = "WITH scope AS (SELECT a.id, a.connection_id, a.media_type, \
     s.status AS sbom_status, s.syft_version, s.generated_at, \
     sc.grype_version, ev.db_version, ev.evaluated_at, \
     CASE WHEN sc.status = 'done' THEN 'checked' \
     WHEN s.status = 'sbom_failed' OR sc.status = 'scan_failed' THEN 'failed' \
     WHEN s.status = 'unsupported' THEN 'unsupported' \
     WHEN sc.status = 'no_database' THEN 'no_database' \
     ELSE 'waiting' END AS state \
     FROM inventory.artifacts a \
     LEFT JOIN inventory.sboms s ON s.artifact_id = a.id \
     LEFT JOIN scan.scans sc ON sc.artifact_id = a.id \
     LEFT JOIN scan.evaluations ev ON ev.artifact_id = a.id \
     WHERE a.removed_at IS NULL AND a.connection_id IS NOT NULL) ";

const MICROS: &str = "* 1000000)::bigint";

/// The fleet counts, by state, with the times the answer needs.
#[derive(Debug, Default, sqlx::FromRow)]
pub struct Counts {
    pub now_us: i64,
    pub connections: i64,
    pub oldest_success_us: Option<i64>,
    pub in_scope: i64,
    pub sbomd: i64,
    pub scanned: i64,
    pub failed: i64,
    pub unsupported: i64,
    pub no_database: i64,
    pub waiting: i64,
    pub last_checked_us: Option<i64>,
    /// The newest imported bundle's `created_at` (Story 4.6); None before the first import.
    pub newest_bundle_us: Option<i64>,
}

/// The artifacts of one state under one connection.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct GapPart {
    pub state: String,
    pub connection_id: Uuid,
    pub url: String,
    pub count: i64,
}

/// A failing connection, since its last failure, with its present artifacts.
#[derive(Debug, sqlx::FromRow)]
pub struct Failing {
    pub connection_id: Uuid,
    pub url: String,
    pub since_us: Option<i64>,
    pub count: i64,
}

/// One tool or DB version among the checked artifacts.
#[derive(Debug, sqlx::FromRow)]
pub struct Version {
    pub name: String,
    pub version: String,
    pub count: i64,
    pub at_us: Option<i64>,
}

/// The current snapshot of one enrichment source (Story 4.3).
#[derive(Debug, sqlx::FromRow)]
pub struct Snapshot {
    pub source: String,
    pub version: String,
    pub retrieved_us: i64,
}

/// Everything the answer is made from, read in one snapshot.
#[derive(Debug, Default)]
pub struct Facts {
    pub counts: Counts,
    pub gaps: Vec<GapPart>,
    pub media_types: Vec<String>,
    pub failing: Vec<Failing>,
    pub versions: Vec<Version>,
    /// When the current DB was retrieved (`activated_at`); None without a current DB or its row.
    pub current_db_at_us: Option<i64>,
    pub estimate_seconds: Option<f64>,
    /// While a re-evaluation run waits: its selection not yet checked against its DB; else None.
    pub reevaluating: Option<i64>,
    pub trend: Vec<trend::Point>,
    /// The newest snapshot of each enrichment source; a source without one is absent.
    pub snapshots: Vec<Snapshot>,
    /// Absent before any cluster agent has reported.
    pub runtime: Option<runtime::Facts>,
}

/// Reads the facts in one repeatable-read, read-only transaction, so the parts agree.
pub async fn read(pool: &PgPool, current_db: Option<&str>) -> Result<Facts, Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let facts = Facts {
        counts: counts(&mut transaction).await?,
        gaps: query_all(&mut transaction, GAPS).await?,
        media_types: sqlx::query_scalar(AssertSqlSafe(format!("{SCOPE}{MEDIA_TYPES}")))
            .fetch_all(&mut *transaction)
            .await?,
        failing: sqlx::query_as(AssertSqlSafe(failing()))
            .fetch_all(&mut *transaction)
            .await?,
        versions: query_all(&mut transaction, &versions()).await?,
        current_db_at_us: match current_db {
            Some(version) => sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT floor(extract(epoch FROM activated_at) {MICROS} \
                 FROM feeds.grype_databases WHERE version = $1"
            )))
            .bind(version)
            .fetch_optional(&mut *transaction)
            .await?
            .flatten(),
            None => None,
        },
        estimate_seconds: sqlx::query_scalar(
            "SELECT extract(epoch FROM pipeline_estimate)::float8 FROM scan.backlog() LIMIT 1",
        )
        .fetch_optional(&mut *transaction)
        .await?
        .flatten(),
        reevaluating: sqlx::query_scalar(AssertSqlSafe(reevaluating()))
            .fetch_one(&mut *transaction)
            .await?,
        trend: trend::read(&mut transaction, None).await?,
        snapshots: sqlx::query_as(AssertSqlSafe(format!(
            "SELECT DISTINCT ON (source) source, version, \
             floor(extract(epoch FROM retrieved_at) {MICROS} AS retrieved_us \
             FROM enrichment.snapshots ORDER BY source, id DESC"
        )))
        .fetch_all(&mut *transaction)
        .await?,
        runtime: runtime::read(&mut transaction).await?,
    };
    transaction.commit().await?;
    Ok(facts)
}

async fn counts(connection: &mut PgConnection) -> Result<Counts, Error> {
    let statement = format!(
        "{SCOPE}SELECT floor(extract(epoch FROM now()) {MICROS} AS now_us, \
         (SELECT count(*) FROM inventory.connections) AS connections, \
         (SELECT floor(extract(epoch FROM min(last_success_at)) {MICROS} \
          FROM inventory.connections) AS oldest_success_us, \
         count(*) AS in_scope, \
         count(*) FILTER (WHERE sbom_status = 'done') AS sbomd, \
         count(*) FILTER (WHERE state = 'checked') AS scanned, \
         count(*) FILTER (WHERE state = 'failed') AS failed, \
         count(*) FILTER (WHERE state = 'unsupported') AS unsupported, \
         count(*) FILTER (WHERE state = 'no_database') AS no_database, \
         count(*) FILTER (WHERE state = 'waiting') AS waiting, \
         floor(extract(epoch FROM max(evaluated_at) FILTER (WHERE state = 'checked')) {MICROS} \
          AS last_checked_us, \
         (SELECT floor(extract(epoch FROM max(created_at)) {MICROS} \
          FROM feeds.bundle_imports) AS newest_bundle_us \
         FROM scope"
    );
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .fetch_one(connection)
        .await?)
}

async fn query_all<T>(connection: &mut PgConnection, tail: &str) -> Result<Vec<T>, Error>
where
    T: for<'row> sqlx::FromRow<'row, sqlx::postgres::PgRow> + Send + Unpin,
{
    Ok(sqlx::query_as(AssertSqlSafe(format!("{SCOPE}{tail}")))
        .fetch_all(connection)
        .await?)
}

/// The in-scope selection of the waiting run (Story 4.2) not yet on its DB or a newer one; NULL
/// when no run waits.
fn reevaluating() -> String {
    format!(
        "SELECT CASE WHEN EXISTS (SELECT 1 FROM reeval.runs WHERE finished_at IS NULL) \
         THEN (SELECT count(*) FROM reeval.runs r JOIN reeval.selected s ON s.version = r.version \
         JOIN inventory.artifacts a ON a.id = s.artifact_id \
         LEFT JOIN scan.scans sc ON sc.artifact_id = s.artifact_id WHERE r.finished_at IS NULL \
         AND a.removed_at IS NULL AND a.connection_id IS NOT NULL \
         AND NOT (sc.status = 'done' AND coalesce({NOT_OLDER}, false))) END"
    )
}

const GAPS: &str = "SELECT s.state, c.id AS connection_id, c.url, count(*) AS count \
     FROM scope s JOIN inventory.connections c ON c.id = s.connection_id \
     WHERE s.state <> 'checked' GROUP BY s.state, c.id, c.url";

const MEDIA_TYPES: &str = "SELECT media_type FROM scope \
     WHERE state = 'unsupported' AND media_type IS NOT NULL \
     GROUP BY media_type ORDER BY count(*) DESC, media_type LIMIT 3";

fn failing() -> String {
    format!(
        "SELECT c.id AS connection_id, c.url, \
         floor(extract(epoch FROM c.last_error_at) {MICROS} AS since_us, \
         (SELECT count(*) FROM inventory.artifacts a WHERE a.connection_id = c.id \
          AND a.removed_at IS NULL) AS count \
         FROM inventory.connections c WHERE c.status = 'failing' ORDER BY c.created_at, c.id"
    )
}

fn versions() -> String {
    let max = |column: &str| format!("floor(extract(epoch FROM max({column})) {MICROS}");
    format!(
        "SELECT 'syft' AS name, syft_version AS version, count(*) AS count, {} AS at_us \
         FROM scope WHERE state = 'checked' AND syft_version IS NOT NULL GROUP BY syft_version \
         UNION ALL SELECT 'grype', grype_version, count(*), {} \
         FROM scope WHERE state = 'checked' GROUP BY grype_version \
         UNION ALL SELECT 'grype_db', s.db_version, count(*), {} \
         FROM scope s JOIN feeds.grype_databases d ON d.version = s.db_version \
         WHERE s.state = 'checked' GROUP BY s.db_version \
         ORDER BY 1, 2",
        max("generated_at"),
        max("evaluated_at"),
        max("d.activated_at"),
    )
}
