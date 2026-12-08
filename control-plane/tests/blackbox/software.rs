//! Story 2.11 helpers: artifact IDs, River jobs of one artifact, ledger entries and SBOM packages
//! written by SQL for the Software tests.

use sqlx::{PgConnection, query};

use super::TestResult;

/// The ID that `posture::artifact` gives artifact `n`.
pub fn id(n: u32) -> String {
    format!("00000000-0000-7000-8000-{n:012}")
}

/// One job of `kind` for artifact `n` on the queue `test`, which the server does not work;
/// `due` is an interval from now (`1 hour`, `-1 minute`).
pub async fn job_for(
    sql: &mut PgConnection,
    kind: &str,
    state: &str,
    n: u32,
    attempt: i16,
    due: &str,
) -> TestResult {
    query(
        "INSERT INTO river.river_job (args, kind, max_attempts, queue, state, attempt, \
         attempted_at, scheduled_at) VALUES (jsonb_build_object('artifact_id', $1::text), $2, \
         32767, 'test', $3::river.river_job_state, $4, CASE WHEN $4 > 0 THEN now() END, \
         now() + $5::interval)",
    )
    .bind(id(n))
    .bind(kind)
    .bind(state)
    .bind(attempt)
    .bind(due)
    .execute(sql)
    .await?;
    Ok(())
}

/// Appends one ledger entry about artifact `n`.
pub async fn entry(
    sql: &mut PgConnection,
    n: u32,
    entry_type: &str,
    payload: serde_json::Value,
    tool_versions: serde_json::Value,
    actor: &str,
) -> TestResult {
    query(
        "SELECT evidence.append(entry_type => $1, subject => 'artifact:' || $2, \
         payload => $3::jsonb, payload_digest => NULL, tool_versions => $4::jsonb, \
         actor => $5, supersedes => NULL)",
    )
    .bind(entry_type)
    .bind(id(n))
    .bind(payload.to_string())
    .bind(tool_versions.to_string())
    .bind(actor)
    .execute(sql)
    .await?;
    Ok(())
}

/// SBOM package rows of artifact `n`: name, version, type and purl.
pub async fn packages(
    sql: &mut PgConnection,
    n: u32,
    rows: &[(&str, &str, &str, Option<&str>)],
) -> TestResult {
    for (name, version, package_type, purl) in rows {
        query(
            "INSERT INTO inventory.sbom_packages (artifact_id, name, version, package_type, purl) \
             VALUES ($1::uuid, $2, $3, $4, $5)",
        )
        .bind(id(n))
        .bind(name)
        .bind(version)
        .bind(package_type)
        .bind(purl)
        .execute(&mut *sql)
        .await?;
    }
    Ok(())
}
