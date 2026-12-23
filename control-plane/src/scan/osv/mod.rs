//! OSV findings (Stories 4.13 and 4.14): the local OSV range evaluation of one artifact's packages, in
//! the ecosystems that `enrichment::osv::ecosystem` maps, against the stored records, read from the
//! database only, its diff written as `osv` findings with `scan.osv_evaluated`; the Grype scan and the
//! follower each call it.

mod follow;
mod merge;
mod severity;

pub use follow::follow;

use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use uuid::Uuid;

use super::{ACTOR, Error, store};
use crate::{
    enrichment::{
        OsvMode,
        osv::{self as records, ecosystem},
        records::IN_SCOPE,
    },
    evidence,
};
use merge::{Candidate, Installed, Matched};

const SOURCE: &str = "osv";
/// The advisory lock key between scans (shared) and a fleet pass (exclusive): 'osv_pass' as ASCII bytes.
const PASS_LOCK: i64 = 8_030_892_712_811_131_763;

/// What one artifact's evaluation changed, and the candidate pairs it could not evaluate.
#[derive(Debug, Default, Clone, Copy)]
pub struct Evaluated {
    pub added: usize,
    pub removed: usize,
    pub not_evaluated: usize,
}

/// A stored record as read: its `severity` and `affected` as JSON text.
#[derive(sqlx::FromRow)]
struct Stored {
    id: String,
    keys: Vec<String>,
    severity: String,
    affected: String,
}

/// Before a scan reads the OSV records: until its commit, a pass that starts waits for it (DW-199).
pub async fn announce_scan(transaction: &mut PgConnection) -> Result<(), Error> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
        .bind(PASS_LOCK)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Waits for the scans announced so far: each is then committed, and a later one reads the snapshot
/// that the caller already saw.
async fn wait_for_scans(pool: &PgPool) -> Result<(), Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(PASS_LOCK)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// Evaluates the artifact's OSV findings in the caller's transaction, after locking its `done` scan
/// row; an artifact out of scope or without a `done` scan is left as it is. In `ids` mode no OSV
/// finding is made and any that exist are removed.
pub async fn evaluate(
    connection: &mut PgConnection,
    artifact_id: Uuid,
    mode: OsvMode,
) -> Result<Evaluated, Error> {
    let in_scope: Option<i32> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT 1 FROM scan.scans sc JOIN inventory.artifacts a ON a.id = sc.artifact_id \
         WHERE sc.artifact_id = $1 AND sc.status = 'done' AND {IN_SCOPE} FOR UPDATE OF sc"
    )))
    .bind(artifact_id)
    .fetch_optional(&mut *connection)
    .await?;
    if in_scope.is_none() {
        return Ok(Evaluated::default());
    }
    let (findings, not_evaluated) = match mode {
        OsvMode::Ids => (Vec::new(), 0),
        OsvMode::Fleet | OsvMode::Full => desired(connection, artifact_id).await?,
    };
    let findings = serde_json::to_string(&findings).map_err(Error::Json)?;
    let dropped = store::drop_absent(connection, artifact_id, SOURCE, &findings).await?;
    let written = store::write(connection, artifact_id, SOURCE, &findings).await?;
    let added = written.iter().filter(|row| row.added).count();
    let evaluated = Evaluated {
        added,
        removed: dropped.len(),
        not_evaluated,
    };
    if dropped.is_empty() && written.is_empty() {
        return Ok(evaluated);
    }
    let snapshot: Option<(i64, String)> = sqlx::query_as(
        "SELECT id, version FROM enrichment.snapshots WHERE source = 'osv' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&mut *connection)
    .await?;
    let keys = |added: bool| -> Vec<serde_json::Value> {
        written
            .iter()
            .filter(|row| row.added == added)
            .map(|row| store::key(&row.vulnerability_id, &row.package_id))
            .collect()
    };
    let removed: Vec<serde_json::Value> = dropped
        .iter()
        .map(|row| store::key(&row.vulnerability_id, &row.package_id))
        .collect();
    let (snapshot_id, version) = snapshot.unzip();
    let fact = evidence::Fact {
        entry_type: "scan.osv_evaluated",
        subject: format!("artifact:{artifact_id}"),
        payload: json!({
            "artifact_id": artifact_id,
            "snapshot_id": snapshot_id,
            "version": version,
            "mode": mode.name(),
            "added": keys(true),
            "changed": keys(false),
            "removed": removed,
        }),
        payload_digest: None,
        tool_versions: json!({ "osv": version }),
        actor: ACTOR,
    };
    evidence::append(connection, &fact).await?;
    Ok(evaluated)
}

/// The OSV findings the stored records give the artifact, and the pairs not evaluated.
async fn desired(
    connection: &mut PgConnection,
    artifact_id: Uuid,
) -> Result<(Vec<super::grype::Finding>, usize), Error> {
    let installed: Vec<Installed> = sqlx::query_as(
        "SELECT purl, name, version, package_type FROM inventory.sbom_packages \
         WHERE artifact_id = $1 AND purl LIKE 'pkg:%' ORDER BY purl, name, version, package_type",
    )
    .bind(artifact_id)
    .fetch_all(&mut *connection)
    .await?;
    let mut keys: Vec<String> = installed
        .iter()
        .filter_map(|row| ecosystem::package(&row.purl))
        .flat_map(|package| package.keys())
        .collect();
    keys.sort();
    keys.dedup();
    if keys.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let stored: Vec<Stored> = sqlx::query_as(
        "SELECT id, keys, severity::text AS severity, affected::text AS affected \
         FROM enrichment.osv_records WHERE withdrawn IS NULL \
         AND enrichment.osv_package_keys(affected) && $1::text[] ORDER BY id",
    )
    .bind(&keys)
    .fetch_all(&mut *connection)
    .await?;
    let candidates = stored
        .into_iter()
        .map(|row| {
            Ok(Candidate {
                id: row.id,
                keys: row.keys,
                severity: serde_json::from_str::<Vec<records::Severity>>(&row.severity)?,
                affected: serde_json::from_str::<Vec<records::Affected>>(&row.affected)?,
            })
        })
        .collect::<Result<Vec<_>, serde_json::Error>>()
        .map_err(Error::Json)?;
    let grype: Vec<Matched> = sqlx::query_as(
        "SELECT purl, package_name, package_version, package_type, aliases FROM scan.findings \
         WHERE artifact_id = $1 AND source = 'grype_db'",
    )
    .bind(artifact_id)
    .fetch_all(&mut *connection)
    .await?;
    Ok(merge::findings(&installed, &candidates, &grype))
}

#[cfg(test)]
mod tests;
