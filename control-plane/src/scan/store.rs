//! The scan job's rows: the stored SBOM it reads, a `done` scan with its findings and ledger entry in
//! one transaction, a `no_database` or `scan_failed` reason, and the scans missing at a start.

use riverqueue::Client;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{ACTOR, Error, Scan, grype::Finding};
use crate::evidence;

/// The jobs inserted per batch by the start's backfill.
const BATCH: usize = 1000;

/// A `done` SBOM: its object and digest.
#[derive(sqlx::FromRow)]
pub struct Sbom {
    pub object_key: String,
    pub sbom_digest: String,
}

/// A finished scan, as `done` records it.
pub struct Done<'a> {
    pub artifact_id: Uuid,
    pub sbom_digest: &'a str,
    pub grype_version: &'a str,
    pub db_version: &'a str,
    pub output_key: &'a str,
    pub findings: &'a [Finding],
}

pub async fn sbom(pool: &PgPool, id: Uuid) -> Result<Option<Sbom>, Error> {
    Ok(sqlx::query_as(
        "SELECT object_key, sbom_digest FROM inventory.sboms WHERE artifact_id = $1 AND status = 'done'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// The scan `done`, its findings replaced (an unchanged one is not written, so it keeps its
/// version) and `scan.completed`, in one transaction.
pub async fn done(pool: &PgPool, scan: &Done<'_>) -> Result<(), Error> {
    let count = i32::try_from(scan.findings.len()).unwrap_or(i32::MAX);
    let findings = serde_json::to_string(scan.findings).map_err(Error::Json)?;
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO scan.scans (artifact_id, status, sbom_digest, grype_version, db_version, \
         finding_count, output_key, evaluated_at) VALUES ($1, 'done', $2, $3, $4, $5, $6, now()) \
         ON CONFLICT (artifact_id) DO UPDATE SET status = 'done', sbom_digest = EXCLUDED.sbom_digest, \
         grype_version = EXCLUDED.grype_version, db_version = EXCLUDED.db_version, \
         finding_count = EXCLUDED.finding_count, output_key = EXCLUDED.output_key, \
         evaluated_at = EXCLUDED.evaluated_at, failure_reason = NULL, failed_at = NULL",
    )
    .bind(scan.artifact_id)
    .bind(scan.sbom_digest)
    .bind(scan.grype_version)
    .bind(scan.db_version)
    .bind(count)
    .bind(scan.output_key)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "DELETE FROM scan.findings f WHERE f.artifact_id = $1 AND NOT EXISTS (SELECT 1 \
         FROM jsonb_to_recordset($2::jsonb) AS n (vulnerability_id text, package_id text) \
         WHERE n.vulnerability_id = f.vulnerability_id AND n.package_id = f.package_id)",
    )
    .bind(scan.artifact_id)
    .bind(&findings)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO scan.findings (artifact_id, package_id, vulnerability_id, aliases, severity, \
         severity_source, description, package_name, package_version, package_type, purl, \
         fix_state, fix_versions) \
         SELECT $1, n.package_id, n.vulnerability_id, \
         ARRAY(SELECT a FROM jsonb_array_elements_text(n.aliases) WITH ORDINALITY AS e (a, i) ORDER BY i), \
         n.severity, n.severity_source, n.description, n.package_name, n.package_version, \
         n.package_type, n.purl, n.fix_state, \
         ARRAY(SELECT v FROM jsonb_array_elements_text(n.fix_versions) WITH ORDINALITY AS e (v, i) ORDER BY i) \
         FROM jsonb_to_recordset($2::jsonb) AS n (package_id text, vulnerability_id text, \
         aliases jsonb, severity text, severity_source text, description text, package_name text, \
         package_version text, package_type text, purl text, fix_state text, fix_versions jsonb) \
         ON CONFLICT (artifact_id, vulnerability_id, package_id) DO UPDATE SET \
         aliases = EXCLUDED.aliases, severity = EXCLUDED.severity, \
         severity_source = EXCLUDED.severity_source, description = EXCLUDED.description, \
         package_name = EXCLUDED.package_name, package_version = EXCLUDED.package_version, \
         package_type = EXCLUDED.package_type, purl = EXCLUDED.purl, fix_state = EXCLUDED.fix_state, \
         fix_versions = EXCLUDED.fix_versions \
         WHERE (scan.findings.aliases, scan.findings.severity, scan.findings.severity_source, \
         scan.findings.description, scan.findings.package_name, scan.findings.package_version, \
         scan.findings.package_type, scan.findings.purl, scan.findings.fix_state, \
         scan.findings.fix_versions) IS DISTINCT FROM (EXCLUDED.aliases, EXCLUDED.severity, \
         EXCLUDED.severity_source, EXCLUDED.description, EXCLUDED.package_name, \
         EXCLUDED.package_version, EXCLUDED.package_type, EXCLUDED.purl, EXCLUDED.fix_state, \
         EXCLUDED.fix_versions)",
    )
    .bind(scan.artifact_id)
    .bind(&findings)
    .execute(&mut *transaction)
    .await?;
    let fact = evidence::Fact {
        entry_type: "scan.completed",
        subject: format!("artifact:{}", scan.artifact_id),
        payload: json!({
            "artifact_id": scan.artifact_id,
            "sbom_digest": scan.sbom_digest,
            "db_version": scan.db_version,
            "finding_count": count,
            "output_key": scan.output_key,
        }),
        payload_digest: Some(scan.output_key.replacen("sha256/", "sha256:", 1)),
        tool_versions: json!({ "grype": scan.grype_version, "grype_db": scan.db_version }),
        actor: ACTOR,
    };
    evidence::append(&mut transaction, &fact).await?;
    transaction.commit().await?;
    Ok(())
}

/// Marks the scan `status` (`no_database` or `scan_failed`) with `reason`; never a `done` scan.
/// `failed_at` is when this status and reason first showed, so a retry writes no history version.
pub async fn not_done(pool: &PgPool, id: Uuid, status: &str, reason: &str) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO scan.scans (artifact_id, status, failure_reason, failed_at) \
         VALUES ($1, $2, $3, now()) ON CONFLICT (artifact_id) DO UPDATE \
         SET status = EXCLUDED.status, failure_reason = EXCLUDED.failure_reason, \
         failed_at = EXCLUDED.failed_at WHERE scan.scans.status <> 'done' \
         AND (scan.scans.status, scan.scans.failure_reason) \
         IS DISTINCT FROM (EXCLUDED.status, EXCLUDED.failure_reason)",
    )
    .bind(id)
    .bind(status)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}

/// Enqueues a scan for each `done` SBOM without a `done` scan (unique per artifact while not
/// finalised); gives the count of new jobs.
pub async fn enqueue_missing(pool: &PgPool, queue: &Client) -> Result<usize, Error> {
    let missing: Vec<Uuid> = sqlx::query_scalar(
        "SELECT s.artifact_id FROM inventory.sboms s WHERE s.status = 'done' AND NOT EXISTS \
         (SELECT 1 FROM scan.scans c WHERE c.artifact_id = s.artifact_id AND c.status = 'done') \
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await?;
    let mut inserted = 0;
    for batch in missing.chunks(BATCH) {
        let jobs = batch.iter().map(|artifact_id| Scan {
            artifact_id: *artifact_id,
        });
        let results = queue.insert_many(jobs).await?;
        inserted += results
            .iter()
            .filter(|result| !result.unique_skipped_as_duplicate)
            .count();
    }
    Ok(inserted)
}
