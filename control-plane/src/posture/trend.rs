//! The open-issue trend (ARCH32): one point a day over 30 days, reconstructed from findings and their history.

use sqlx::PgConnection;
use uuid::Uuid;

use super::Error;

/// Open issues at one point, in Unix microseconds.
#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Point {
    pub at_us: i64,
    pub open: i64,
}

/// An issue is open at a point when one of its findings was valid then on an artifact in scope then.
/// Each finding version on each artifact version covers a run of points (k days before `now()`);
/// a 31-bit mask per issue joins its runs, so each point counts issues with no sort of the keys.
/// NOTE: history rows that closed over 31 days ago cover no point; the `valid_to` bound prunes
/// those partitions (no index yet, DW-73). `first` reads all history, so it stays unfiltered.
/// `$1` restricts every part to one artifact (Story 2.11); NULL keeps the fleet.
const TREND: &str = "WITH findings AS (SELECT artifact_id, vulnerability_id, package_type, \
     package_name, package_version, valid_from, 'infinity'::timestamptz AS valid_to \
     FROM scan.findings WHERE $1::uuid IS NULL OR artifact_id = $1 \
     UNION ALL SELECT artifact_id, vulnerability_id, package_type, \
     package_name, package_version, valid_from, valid_to FROM scan.findings_history \
     WHERE valid_to > now() - interval '31 days' AND ($1::uuid IS NULL OR artifact_id = $1)), \
     artifacts AS (SELECT id, valid_from, 'infinity'::timestamptz AS valid_to \
     FROM inventory.artifacts WHERE removed_at IS NULL AND connection_id IS NOT NULL \
     AND ($1::uuid IS NULL OR id = $1) \
     UNION ALL SELECT id, valid_from, valid_to FROM inventory.artifacts_history \
     WHERE removed_at IS NULL AND connection_id IS NOT NULL \
     AND valid_to > now() - interval '31 days' AND ($1::uuid IS NULL OR id = $1)), \
     spans AS (SELECT f.vulnerability_id, f.package_type, f.package_name, f.package_version, \
     greatest(f.valid_from, a.valid_from) AS valid_from, least(f.valid_to, a.valid_to) AS valid_to \
     FROM findings f JOIN artifacts a ON a.id = f.artifact_id), \
     covered AS (SELECT vulnerability_id, package_type, package_name, package_version, \
     CASE WHEN valid_to = 'infinity' THEN 0 ELSE greatest(0, floor((extract(epoch FROM now()) \
     - extract(epoch FROM valid_to)) / 86400)::int4 + 1) END AS first_k, \
     least(30, floor((extract(epoch FROM now()) - extract(epoch FROM valid_from)) / 86400)::int4) \
     AS last_k FROM spans WHERE valid_from < valid_to), \
     masks AS MATERIALIZED (SELECT bit_or(((1::int8 << (last_k + 1)) - 1) \
     # ((1::int8 << first_k) - 1)) AS mask FROM covered WHERE first_k <= last_k \
     GROUP BY vulnerability_id, package_type, package_name, package_version), \
     first AS (SELECT floor((extract(epoch FROM now()) - extract(epoch FROM \
     least((SELECT min(valid_from) FROM scan.findings WHERE $1::uuid IS NULL OR artifact_id = $1), \
     (SELECT min(valid_from) FROM scan.findings_history \
     WHERE $1::uuid IS NULL OR artifact_id = $1)))) / 86400)::int4 AS days) \
     SELECT floor(extract(epoch FROM now() - make_interval(hours => 24 * k)) * 1000000)::int8 \
     AS at_us, (SELECT count(*) FROM masks WHERE mask & (1::int8 << k) <> 0) AS open \
     FROM generate_series(30, 0, -1) AS k, first WHERE k <= first.days ORDER BY k DESC";

/// The points from the first recorded finding on (of `artifact`, when given); none before any finding.
pub async fn read(
    connection: &mut PgConnection,
    artifact: Option<Uuid>,
) -> Result<Vec<Point>, Error> {
    Ok(sqlx::query_as(TREND)
        .bind(artifact)
        .fetch_all(connection)
        .await?)
}
