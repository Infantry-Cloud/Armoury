//! The run rows: a run's start (the older waiting run superseded, its selection and scan jobs in
//! one transaction) and its finish with `reeval.fleet_evaluated`.

use jiff::Timestamp;
use riverqueue::{Client, InsertOpts, database::begin_postgres};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use super::{ACTOR, Error, NOT_OLDER, delta::Delta};
use crate::{enrichment::records::IN_SCOPE, evidence, scan::Scan};

/// The jobs inserted per batch.
const BATCH: usize = 1000;
/// River runs lower numbers first; a first scan has the default, 1.
const RECHECK_PRIORITY: i16 = 2;

/// An open scan job before its third failure: its artifact waits its turn or a retry (DW-180).
/// ponytail: the job's failures count, also those before this run; a rescan that fails longer counts
/// as `not_reevaluated`, and its later retry still corrects it.
const WAITING_JOB: &str = "j.kind = 'scan.artifact' \
     AND j.state IN ('available', 'pending', 'scheduled', 'running', 'retryable') \
     AND coalesce(cardinality(j.errors), 0) < 3";

/// Selects in scope for run `$1` (`$2` previous DB or NULL, `$3` keys, `$4` IDs) by the effective version
/// after the latest started run (`scan.evaluations`' rule); an unindexed SBOM is always selected.
fn select() -> String {
    format!(
        "WITH last AS (SELECT r.version, r.started_at, d.built FROM reeval.runs r \
     JOIN feeds.grype_databases d ON d.version = r.version WHERE r.version <> $1 \
     ORDER BY r.started_at DESC, d.built DESC LIMIT 1), \
     done AS (SELECT sc.artifact_id, CASE WHEN last.version IS NULL OR own.built >= last.built \
     OR sc.evaluated_at > last.started_at OR EXISTS (SELECT 1 FROM reeval.selected s \
     WHERE s.version = last.version AND s.artifact_id = sc.artifact_id) \
     THEN sc.db_version ELSE last.version END AS effective \
     FROM scan.scans sc JOIN feeds.grype_databases own ON own.version = sc.db_version \
     JOIN inventory.artifacts a ON a.id = sc.artifact_id \
     LEFT JOIN last ON true WHERE sc.status = 'done' AND sc.db_version <> $1 AND {IN_SCOPE}) \
     INSERT INTO reeval.selected (version, artifact_id) SELECT $1, d.artifact_id FROM done d \
     WHERE d.effective IS DISTINCT FROM $2 \
     OR d.artifact_id IN (SELECT k.artifact_id FROM inventory.sbom_match_keys k WHERE k.keys && $3) \
     OR d.artifact_id NOT IN (SELECT k.artifact_id FROM inventory.sbom_match_keys k) \
     OR d.artifact_id IN (SELECT f.artifact_id FROM scan.findings f WHERE f.aliases && $4) \
     RETURNING artifact_id"
    )
}

/// A run to start: the current DB, and the previous DB with its delta (None: a full run).
pub struct Run<'a> {
    pub version: &'a str,
    pub previous: Option<(&'a str, &'a Delta)>,
    pub diff_key: Option<&'a str>,
}

/// A started run: what it selected and the waiting runs it superseded.
#[derive(Debug)]
pub struct Started {
    pub selected: usize,
    pub superseded: Vec<String>,
}

/// A finished run, as its ledger entry records it.
#[derive(Debug, sqlx::FromRow)]
pub struct Finished {
    pub version: String,
    pub previous_version: Option<String>,
    pub mode: String,
    pub selected: i32,
    pub not_reevaluated: i32,
    pub diff_key: Option<String>,
    pub started_us: i64,
    pub finished_us: i64,
}

pub async fn has_run(pool: &PgPool, version: &str) -> Result<bool, Error> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM reeval.runs WHERE version = $1)")
            .bind(version)
            .fetch_one(pool)
            .await?,
    )
}

/// Starts the run in one transaction; None when it exists already.
pub async fn start(pool: &PgPool, queue: &Client, run: &Run<'_>) -> Result<Option<Started>, Error> {
    let mut transaction = begin_postgres(pool).await?;
    let previous = run.previous.map(|(version, _)| version);
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO reeval.runs (version, previous_version, mode, started_at, diff_key) \
         VALUES ($1, $2, CASE WHEN $2::text IS NULL THEN 'full' ELSE 'delta' END, now(), $3) \
         ON CONFLICT (version) DO NOTHING RETURNING version",
    )
    .bind(run.version)
    .bind(previous)
    .bind(run.diff_key)
    .fetch_optional(&mut *transaction)
    .await?;
    if inserted.is_none() {
        return Ok(None);
    }
    let superseded: Vec<String> = sqlx::query_scalar(
        "UPDATE reeval.runs SET finished_at = now(), outcome = 'superseded' \
         WHERE finished_at IS NULL AND version <> $1 RETURNING version",
    )
    .bind(run.version)
    .fetch_all(&mut *transaction)
    .await?;
    let empty = Delta::default();
    let delta = run.previous.map_or(&empty, |(_, delta)| delta);
    let selected: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(select()))
        .bind(run.version)
        .bind(previous)
        .bind(&delta.keys)
        .bind(&delta.ids)
        .fetch_all(&mut *transaction)
        .await?;
    sqlx::query("UPDATE reeval.runs SET selected = $2 WHERE version = $1")
        .bind(run.version)
        .bind(i32::try_from(selected.len()).unwrap_or(i32::MAX))
        .execute(&mut *transaction)
        .await?;
    for batch in selected.chunks(BATCH) {
        // Behind first scans (priority 1): a fleet-wide re-check never delays new software.
        let jobs = batch.iter().map(|artifact_id| {
            let scan = Scan {
                artifact_id: *artifact_id,
            };
            (scan, InsertOpts::default().with_priority(RECHECK_PRIORITY))
        });
        queue.insert_many(jobs).tx(&mut transaction).await?;
    }
    transaction.commit().await?;
    Ok(Some(Started {
        selected: selected.len(),
        superseded,
    }))
}

/// Finishes each waiting run none of whose selection still waits, with its ledger entry.
pub async fn finish_ready(pool: &PgPool) -> Result<Vec<Finished>, Error> {
    let ready: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT r.version FROM reeval.runs r WHERE r.finished_at IS NULL AND NOT EXISTS \
         (SELECT 1 FROM river.river_job j WHERE {WAITING_JOB} AND j.args->>'artifact_id' IN \
         (SELECT s.artifact_id::text FROM reeval.selected s WHERE s.version = r.version)) \
         ORDER BY r.started_at"
    )))
    .fetch_all(pool)
    .await?;
    let mut finished = Vec::new();
    for version in ready {
        if let Some(run) = finish(pool, &version).await? {
            finished.push(run);
        }
    }
    Ok(finished)
}

/// The run `evaluated`, counting its selection not checked against its DB, and its entry.
async fn finish(pool: &PgPool, version: &str) -> Result<Option<Finished>, Error> {
    let mut transaction = pool.begin().await?;
    let found: Option<Finished> = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reeval.runs r SET finished_at = now(), outcome = 'evaluated', not_reevaluated = \
         (SELECT count(*) FROM reeval.selected s LEFT JOIN scan.scans sc \
         ON sc.artifact_id = s.artifact_id WHERE s.version = r.version \
         AND NOT (sc.status = 'done' AND coalesce({NOT_OLDER}, false))) \
         WHERE r.version = $1 AND r.finished_at IS NULL \
         RETURNING r.version, r.previous_version, r.mode, r.selected, r.not_reevaluated, r.diff_key, \
         floor(extract(epoch FROM r.started_at) * 1000000)::bigint AS started_us, \
         floor(extract(epoch FROM r.finished_at) * 1000000)::bigint AS finished_us"
    )))
    .bind(version)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(run) = found else {
        return Ok(None);
    };
    let time = |micros: i64| {
        Timestamp::from_microsecond(micros)
            .map(|at| at.to_string())
            .unwrap_or_default()
    };
    let fact = evidence::Fact {
        entry_type: "reeval.fleet_evaluated",
        subject: format!("grype_db:{}", run.version),
        payload: json!({
            "summary": format!("fleet evaluated against Grype DB {}", run.version),
            "version": run.version,
            "previous_version": run.previous_version,
            "mode": run.mode,
            "selected": run.selected,
            "not_reevaluated": run.not_reevaluated,
            "diff_key": run.diff_key,
            "started_at": time(run.started_us),
            "finished_at": time(run.finished_us),
        }),
        payload_digest: run
            .diff_key
            .as_ref()
            .map(|key| key.replacen("sha256/", "sha256:", 1)),
        tool_versions: json!({ "grype_db": run.version }),
        actor: ACTOR,
    };
    evidence::append(&mut transaction, &fact).await?;
    transaction.commit().await?;
    Ok(Some(run))
}
