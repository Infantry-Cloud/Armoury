//! The scan job's rows: the stored SBOM it reads, a `done` scan with its findings, its OSV findings and
//! ledger entry in one transaction (on a re-evaluation also the findings it resolved and their changes), a
//! `no_database` or `scan_failed` reason, and the scans missing at a start.

use riverqueue::Client;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{ACTOR, Error, Scan, grype::Finding, osv};
use crate::{enrichment::OsvMode, evidence};

/// The jobs inserted per batch by the start's backfill.
const BATCH: usize = 1000;
/// A Grype scan replaces only its own findings; `scan.completed` counts only these.
const GRYPE: &str = "grype_db";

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
    /// The instance's OSV mode, which the same transaction evaluates the artifact's OSV findings in.
    pub osv_mode: OsvMode,
}

pub async fn sbom(pool: &PgPool, id: Uuid) -> Result<Option<Sbom>, Error> {
    Ok(sqlx::query_as(
        "SELECT object_key, sbom_digest FROM inventory.sboms WHERE artifact_id = $1 AND status = 'done'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// A finding the scan dropped, as `scan.resolved_findings` keeps it.
#[derive(sqlx::FromRow)]
pub(super) struct Dropped {
    pub vulnerability_id: String,
    pub package_id: String,
    package_name: String,
    package_version: String,
}

/// A finding the scan added (else changed).
#[derive(sqlx::FromRow)]
pub(super) struct Written {
    pub vulnerability_id: String,
    pub package_id: String,
    pub added: bool,
}

pub(super) fn key(vulnerability_id: &str, package_id: &str) -> serde_json::Value {
    json!({ "vulnerability_id": vulnerability_id, "package_id": package_id })
}

/// The scan `done`, changed findings written, `scan.completed` and the OSV findings evaluated, in one
/// transaction; on a re-evaluation (same SBOM, other DB) also the resolved findings and `scan.reevaluated` (FR8).
pub async fn done(pool: &PgPool, scan: &Done<'_>) -> Result<(), Error> {
    let count = i32::try_from(scan.findings.len()).unwrap_or(i32::MAX);
    let findings = serde_json::to_string(scan.findings).map_err(Error::Json)?;
    let mut transaction = pool.begin().await?;
    let before: Option<(String, String)> = sqlx::query_as(
        "SELECT sbom_digest, db_version FROM scan.scans WHERE artifact_id = $1 \
         AND status = 'done' FOR UPDATE",
    )
    .bind(scan.artifact_id)
    .fetch_optional(&mut *transaction)
    .await?;
    let previous_db = before
        .filter(|(digest, db)| digest == scan.sbom_digest && db != scan.db_version)
        .map(|(_, db)| db);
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
    let dropped = drop_absent(&mut transaction, scan.artifact_id, GRYPE, &findings).await?;
    let written = write(&mut transaction, scan.artifact_id, GRYPE, &findings).await?;
    osv::announce_scan(&mut transaction).await?;
    // Before the scan's own entries: the first append holds the ledger chain until the commit.
    osv::evaluate(&mut transaction, scan.artifact_id, scan.osv_mode).await?;
    if let Some(previous_db) = previous_db {
        reevaluated(&mut transaction, scan, &previous_db, &dropped, &written).await?;
    }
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

/// Deletes the artifact's `source` findings that `findings` (JSON) does not hold.
pub(super) async fn drop_absent(
    connection: &mut PgConnection,
    artifact_id: Uuid,
    source: &str,
    findings: &str,
) -> Result<Vec<Dropped>, Error> {
    Ok(sqlx::query_as(
        "DELETE FROM scan.findings f WHERE f.artifact_id = $1 AND f.source = $3 AND NOT EXISTS \
         (SELECT 1 FROM jsonb_to_recordset($2::jsonb) AS n (vulnerability_id text, package_id text) \
         WHERE n.vulnerability_id = f.vulnerability_id AND n.package_id = f.package_id) \
         RETURNING f.vulnerability_id, f.package_id, f.package_name, f.package_version",
    )
    .bind(artifact_id)
    .bind(findings)
    .bind(source)
    .fetch_all(connection)
    .await?)
}

/// Writes `findings` (JSON) as the artifact's `source` findings; an unchanged row is not written,
/// and a row of the other source is never touched.
pub(super) async fn write(
    connection: &mut PgConnection,
    artifact_id: Uuid,
    source: &str,
    findings: &str,
) -> Result<Vec<Written>, Error> {
    Ok(sqlx::query_as(
        "INSERT INTO scan.findings (artifact_id, package_id, vulnerability_id, aliases, severity, \
         severity_source, description, package_name, package_version, package_type, purl, \
         fix_state, fix_versions, cvss, source) \
         SELECT $1, n.package_id, n.vulnerability_id, \
         ARRAY(SELECT a FROM jsonb_array_elements_text(n.aliases) WITH ORDINALITY AS e (a, i) ORDER BY i), \
         n.severity, n.severity_source, n.description, n.package_name, n.package_version, \
         n.package_type, n.purl, n.fix_state, \
         ARRAY(SELECT v FROM jsonb_array_elements_text(n.fix_versions) WITH ORDINALITY AS e (v, i) ORDER BY i), \
         n.cvss, $3 \
         FROM jsonb_to_recordset($2::jsonb) AS n (package_id text, vulnerability_id text, \
         aliases jsonb, severity text, severity_source text, description text, package_name text, \
         package_version text, package_type text, purl text, fix_state text, fix_versions jsonb, \
         cvss jsonb) \
         ON CONFLICT (artifact_id, vulnerability_id, package_id) DO UPDATE SET \
         aliases = EXCLUDED.aliases, severity = EXCLUDED.severity, \
         severity_source = EXCLUDED.severity_source, description = EXCLUDED.description, \
         package_name = EXCLUDED.package_name, package_version = EXCLUDED.package_version, \
         package_type = EXCLUDED.package_type, purl = EXCLUDED.purl, fix_state = EXCLUDED.fix_state, \
         fix_versions = EXCLUDED.fix_versions, cvss = EXCLUDED.cvss \
         WHERE scan.findings.source = $3 AND (scan.findings.aliases, scan.findings.severity, \
         scan.findings.severity_source, scan.findings.description, scan.findings.package_name, \
         scan.findings.package_version, scan.findings.package_type, scan.findings.purl, \
         scan.findings.fix_state, scan.findings.fix_versions, scan.findings.cvss) \
         IS DISTINCT FROM (EXCLUDED.aliases, EXCLUDED.severity, EXCLUDED.severity_source, \
         EXCLUDED.description, EXCLUDED.package_name, EXCLUDED.package_version, \
         EXCLUDED.package_type, EXCLUDED.purl, EXCLUDED.fix_state, EXCLUDED.fix_versions, \
         EXCLUDED.cvss) \
         RETURNING vulnerability_id, package_id, xmax = 0 AS added",
    )
    .bind(artifact_id)
    .bind(findings)
    .bind(source)
    .fetch_all(connection)
    .await?)
}

/// The findings a re-evaluation resolved, and its `scan.reevaluated` entry when anything changed.
async fn reevaluated(
    connection: &mut sqlx::PgConnection,
    scan: &Done<'_>,
    previous_db: &str,
    dropped: &[Dropped],
    written: &[Written],
) -> Result<(), Error> {
    let column = |field: fn(&Dropped) -> &str| -> Vec<&str> { dropped.iter().map(field).collect() };
    sqlx::query(
        "INSERT INTO scan.resolved_findings (artifact_id, vulnerability_id, package_id, \
         package_name, package_version, previous_version, resolved_by, resolved_at) \
         SELECT $1, v, p, n, pv, $6, $7, now() \
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[]) AS r (v, p, n, pv) \
         ON CONFLICT DO NOTHING",
    )
    .bind(scan.artifact_id)
    .bind(column(|row| &row.vulnerability_id))
    .bind(column(|row| &row.package_id))
    .bind(column(|row| &row.package_name))
    .bind(column(|row| &row.package_version))
    .bind(previous_db)
    .bind(scan.db_version)
    .execute(&mut *connection)
    .await?;
    if dropped.is_empty() && written.is_empty() {
        return Ok(());
    }
    let keys = |added: bool| -> Vec<serde_json::Value> {
        written
            .iter()
            .filter(|row| row.added == added)
            .map(|row| key(&row.vulnerability_id, &row.package_id))
            .collect()
    };
    let resolved: Vec<serde_json::Value> = dropped
        .iter()
        .map(|row| key(&row.vulnerability_id, &row.package_id))
        .collect();
    let fact = evidence::Fact {
        entry_type: "scan.reevaluated",
        subject: format!("artifact:{}", scan.artifact_id),
        payload: json!({
            "artifact_id": scan.artifact_id,
            "sbom_digest": scan.sbom_digest,
            "previous_db_version": previous_db,
            "db_version": scan.db_version,
            "added": keys(true),
            "changed": keys(false),
            "resolved": resolved,
        }),
        payload_digest: Some(scan.output_key.replacen("sha256/", "sha256:", 1)),
        tool_versions: json!({ "grype": scan.grype_version, "grype_db": scan.db_version }),
        actor: ACTOR,
    };
    evidence::append(connection, &fact).await?;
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
