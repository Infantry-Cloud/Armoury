//! The CVE List and OSV record rows: the reads that plan a check, and an activation that inserts the
//! snapshot, upserts its records (content changes only) and appends its ledger entry in the caller's transaction.

use std::collections::HashMap;

use jiff::{Timestamp, civil::Date};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use tokio::sync::mpsc;

mod upsert;

use super::{Error, Feed, cve, osv};
use crate::evidence;
use upsert::{upsert_cve, upsert_osv};

const ACTOR: &str = "system:enrichment";
/// Records per upsert statement and per channel message.
pub const BATCH: usize = 1000;
/// Batches the parser may run ahead of the database.
pub const QUEUED: usize = 4;
/// The issues in scope: what the fleet-scoped reads join (the Story 2.9 rule).
pub(crate) const IN_SCOPE: &str = "a.removed_at IS NULL AND a.connection_id IS NOT NULL";

/// Records from the parser, in order; an `Err` stops the activation and writes nothing.
pub enum Batch {
    Cve(Vec<cve::Record>),
    Osv(Vec<osv::Record>),
}

impl Batch {
    fn len(&self) -> usize {
        match self {
            Self::Cve(records) => records.len(),
            Self::Osv(records) => records.len(),
        }
    }
}

/// `records` in batches, all queued already: for documents small enough to parse whole first.
pub fn ready<T>(
    mut records: Vec<T>,
    wrap: fn(Vec<T>) -> Batch,
) -> mpsc::Receiver<Result<Batch, Error>> {
    let mut batches = Vec::new();
    while !records.is_empty() {
        let rest = records.split_off(records.len().min(BATCH));
        batches.push(wrap(std::mem::replace(&mut records, rest)));
    }
    let (sender, receiver) = mpsc::channel(batches.len().max(1));
    for batch in batches {
        // The channel holds every batch, so no send can fail.
        let _ = sender.try_send(Ok(batch));
    }
    receiver
}

/// The facts of a document or run that writes records, as its snapshot row and ledger entry keep them.
pub struct Written<'a> {
    pub feed: Feed,
    pub url: &'a str,
    pub version: &'a str,
    pub published: Timestamp,
    pub retrieved_at: Timestamp,
    pub checksum: &'a str,
    /// The records of the document (CVE List) or the records written (OSV).
    pub entries: usize,
    /// `("kind", "baseline")`, `("kind", "delta")` or `("mode", "ids" | "fleet" | "full")`.
    pub detail: (&'static str, &'a str),
}

/// The newest CVE List snapshot's version; None before the first.
pub async fn cve_version(pool: &PgPool) -> Result<Option<Date>, Error> {
    let version: Option<String> = sqlx::query_scalar(
        "SELECT version FROM enrichment.snapshots WHERE source = 'cve_list' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    version
        .map(|version| {
            version.parse().map_err(|_| {
                Error::Invalid(format!("the stored version {version:?} is not a date"))
            })
        })
        .transpose()
}

/// A stored OSV record, as a check or a bundle compares it with the record it read.
pub struct StoredOsv {
    /// `modified`, in microseconds.
    pub modified: i64,
    /// A `GHSA-` record without a severity: a release before Story 4.14 did not keep its word.
    pub unrated: bool,
}

impl StoredOsv {
    /// True when `record` is the same version and gives the severity that the stored one lacks.
    pub fn gains_severity(&self, record: &osv::Record) -> bool {
        self.unrated
            && self.modified == record.modified.as_microsecond()
            && !record.severity.is_empty()
    }
}

/// Each stored OSV record by its ID.
pub async fn stored_osv(pool: &PgPool) -> Result<HashMap<String, StoredOsv>, Error> {
    let rows: Vec<(String, i64, bool)> = sqlx::query_as(
        "SELECT id, floor(extract(epoch FROM modified) * 1000000)::bigint, \
         id LIKE 'GHSA-%' AND severity = '[]' FROM enrichment.osv_records",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, modified, unrated)| (id, StoredOsv { modified, unrated }))
        .collect())
}

/// The distinct purls of the packages in the stored SBOMs of software in scope.
pub async fn fleet_purls(pool: &PgPool) -> Result<Vec<String>, Error> {
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT p.purl FROM inventory.sbom_packages p \
         JOIN inventory.artifacts a ON a.id = p.artifact_id \
         WHERE {IN_SCOPE} AND p.purl LIKE 'pkg:%' ORDER BY 1"
    )))
    .fetch_all(pool)
    .await?)
}

/// The aliases of findings in scope (an offline bundle's scope manifest).
pub async fn fleet_aliases(pool: &PgPool) -> Result<Vec<String>, Error> {
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT alias FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {IN_SCOPE} ORDER BY 1"
    )))
    .fetch_all(pool)
    .await?)
}

/// The aliases of findings in scope that no stored OSV record's keys cover.
pub async fn uncovered_aliases(pool: &PgPool) -> Result<Vec<String>, Error> {
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT alias FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {IN_SCOPE} \
         AND NOT EXISTS (SELECT 1 FROM enrichment.osv_records r WHERE r.keys @> ARRAY[alias]) ORDER BY 1"
    )))
    .fetch_all(pool)
    .await?)
}

/// The stored OSV records that join a finding in scope, with their snapshot's retrieval (microseconds).
pub async fn fleet_records(pool: &PgPool) -> Result<Vec<(String, i64)>, Error> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT r.id, floor(extract(epoch FROM s.retrieved_at) * 1000000)::bigint \
         FROM enrichment.osv_records r JOIN enrichment.snapshots s ON s.id = r.snapshot_id \
         WHERE EXISTS (SELECT 1 FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {IN_SCOPE} AND f.aliases && r.keys) ORDER BY 1"
    )))
    .fetch_all(pool)
    .await?)
}

/// Activates `written` with the records `batches` gives, in the caller's transaction, which a failed
/// step or batch must roll back. None, writing nothing, when the same version and checksum is stored.
/// Gives the snapshot ID and the records whose content changed.
/// `deferred` holds its ledger entry for the caller (the bundle import); None appends it now.
pub async fn activate(
    transaction: &mut PgConnection,
    written: &Written<'_>,
    mut batches: mpsc::Receiver<Result<Batch, Error>>,
    deferred: Option<&mut evidence::Deferred>,
) -> Result<Option<(i64, u64)>, Error> {
    let entries = i32::try_from(written.entries)
        .map_err(|_| Error::Invalid(format!("it has {} records", written.entries)))?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ($1, $2, $3::timestamptz, $4::timestamptz, $5, $6) \
         ON CONFLICT (source, version, checksum) DO NOTHING RETURNING id",
    )
    .bind(written.feed.name())
    .bind(written.version)
    .bind(written.published.to_string())
    .bind(written.retrieved_at.to_string())
    .bind(written.checksum)
    .bind(entries)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(id) = id else {
        return Ok(None);
    };
    let (mut changed, mut received) = (0, 0);
    while let Some(batch) = batches.recv().await {
        let batch = batch?;
        received += batch.len();
        changed += match batch {
            Batch::Cve(records) => upsert_cve(&mut *transaction, id, &records).await?,
            Batch::Osv(records) => upsert_osv(&mut *transaction, id, &records).await?,
        };
    }
    // A parser that stopped without a failure (a panic) must not commit part of the document.
    if received != written.entries {
        return Err(Error::Invalid(format!(
            "{received} of its {} records arrived",
            written.entries
        )));
    }
    let feed = written.feed.name();
    let mut payload = json!({
        "url": written.url,
        "version": written.version,
        "published": written.published.to_string(),
        "retrieved_at": written.retrieved_at.to_string(),
        "checksum": written.checksum,
        "entries": entries,
    });
    payload[written.detail.0] = json!(written.detail.1);
    let entry_type = format!("enrichment.{feed}.activated");
    let fact = evidence::Fact {
        entry_type: &entry_type,
        subject: format!("enrichment_snapshot:{id}"),
        payload,
        payload_digest: None,
        tool_versions: json!({}),
        actor: ACTOR,
    };
    evidence::append_or_defer(&mut *transaction, fact, deferred).await?;
    Ok(Some((id, changed)))
}
