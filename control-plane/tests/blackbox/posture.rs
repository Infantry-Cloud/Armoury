//! Story 2.9 helpers: inventory, SBOM, scan, connection and River rows written by SQL for the posture
//! tests, and the age of an answer's time.

use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, query};

use super::TestResult;

pub fn digest(n: u32) -> String {
    format!("sha256:{n:064x}")
}

/// One connection with `setting` applied (an `UPDATE ... SET` list).
pub async fn connection(
    owner: &mut PgConnection,
    id: &str,
    url: &str,
    setting: &str,
) -> TestResult {
    query(
        "INSERT INTO inventory.connections (id, url, auth_type, discovery_mode, created_by) \
         VALUES ($1::uuid, $2, 'anonymous', 'catalog', 'test')",
    )
    .bind(id)
    .bind(url)
    .execute(&mut *owner)
    .await?;
    query(AssertSqlSafe(format!(
        "UPDATE inventory.connections SET {setting} WHERE id = $1::uuid"
    )))
    .bind(id)
    .execute(owner)
    .await?;
    Ok(())
}

/// One present artifact; `removed` marks it no longer present.
pub async fn artifact(
    owner: &mut PgConnection,
    n: u32,
    connection: &str,
    media_type: Option<&str>,
    removed: bool,
) -> TestResult {
    query(
        "INSERT INTO inventory.artifacts (id, connection_id, artifact_type, repository, digest, \
         discovered_at, media_type, removed_at) VALUES (('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid, \
         $2::uuid, CASE WHEN $3::text IS NULL THEN 'image' ELSE 'oci_artifact' END, 'app', $4, now(), $3, \
         CASE WHEN $5 THEN now() END)",
    )
    .bind(n.to_string())
    .bind(connection)
    .bind(media_type)
    .bind(digest(n))
    .bind(removed)
    .execute(owner)
    .await?;
    Ok(())
}

/// The SBOM row of artifact `n`: `done` (6 min ago), `sbom_failed` or `unsupported`.
pub async fn sbom(owner: &mut PgConnection, n: u32, status: &str) -> TestResult {
    let statement = "INSERT INTO inventory.sboms (artifact_id, status, object_key, sbom_digest, syft_version, \
         package_count, generated_at, failure_reason, failed_at) \
         SELECT ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid, $2, \
         CASE WHEN $2 = 'done' THEN 'sha256/' || substr($3, 8) END, CASE WHEN $2 = 'done' THEN $3 END, \
         CASE WHEN $2 = 'done' THEN '1.57.2' END, CASE WHEN $2 = 'done' THEN 3 END, \
         CASE WHEN $2 = 'done' THEN now() - interval '6 minutes' END, \
         CASE WHEN $2 <> 'done' THEN 'test' END, CASE WHEN $2 <> 'done' THEN now() END";
    query(statement)
        .bind(n.to_string())
        .bind(status)
        .bind(digest(n))
        .execute(owner)
        .await?;
    Ok(())
}

/// The scan row of artifact `n`: `done` (5 min ago) with `db`, `no_database` or `scan_failed`.
pub async fn scan(owner: &mut PgConnection, n: u32, status: &str, db: &str) -> TestResult {
    let statement = "INSERT INTO scan.scans (artifact_id, status, sbom_digest, grype_version, db_version, \
         finding_count, output_key, evaluated_at, failure_reason, failed_at) \
         SELECT ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid, $2, \
         CASE WHEN $2 = 'done' THEN $3 END, CASE WHEN $2 = 'done' THEN '0.122.1' END, \
         CASE WHEN $2 = 'done' THEN $4 END, CASE WHEN $2 = 'done' THEN 0 END, \
         CASE WHEN $2 = 'done' THEN 'sha256/' || substr($3, 8) END, \
         CASE WHEN $2 = 'done' THEN now() - interval '5 minutes' END, \
         CASE WHEN $2 <> 'done' THEN 'test' END, CASE WHEN $2 <> 'done' THEN now() END";
    query(statement)
        .bind(n.to_string())
        .bind(status)
        .bind(digest(n))
        .bind(db)
        .execute(owner)
        .await?;
    Ok(())
}

/// `count` River jobs of `kind` in `state` on the queue `test`, which the server does not work;
/// completed ones were attempted 20 min and finalised 1 min ago, so their rate window is 15 min.
pub async fn jobs(sql: &mut PgConnection, kind: &str, state: &str, count: i32) -> TestResult {
    query(
        "INSERT INTO river.river_job (args, kind, max_attempts, queue, state, attempt, \
         attempted_at, finalized_at) SELECT '{}', $1, 25, 'test', $2::river.river_job_state, \
         CASE WHEN $2 = 'completed' THEN 1 ELSE 0 END, \
         CASE WHEN $2 = 'completed' THEN now() - interval '20 minutes' END, \
         CASE WHEN $2 = 'completed' THEN now() - interval '1 minute' END \
         FROM generate_series(1, $3)",
    )
    .bind(kind)
    .bind(state)
    .bind(count)
    .execute(sql)
    .await?;
    Ok(())
}

pub fn timestamp(value: &Value) -> TestResult<Timestamp> {
    Ok(value.as_str().ok_or("not a time")?.parse()?)
}

/// Asserts that `value` is `ago` before `as_of`, within 30 s for the time between write and read.
pub fn assert_ago(as_of: Timestamp, value: &Value, ago: SignedDuration, what: &str) -> TestResult {
    let gap = as_of.duration_since(timestamp(value)?) - ago;
    assert!(
        gap.abs() <= SignedDuration::from_secs(30),
        "{what}: {value} is {gap} off"
    );
    Ok(())
}
