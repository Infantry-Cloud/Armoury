//! The snapshot rows: a source's current checksum and publication, and an activation that inserts
//! the snapshot, its entries and its ledger entry and deletes the older entries, in the caller's transaction.

use jiff::Timestamp;
use serde_json::json;
use sqlx::{PgConnection, PgPool};

use super::{Error, Feed, end_of_life, epss, kev};
use crate::evidence;

const ACTOR: &str = "system:enrichment";

/// A validated document's facts, as its row and ledger entry record them.
pub struct Snapshot<'a> {
    pub feed: Feed,
    /// The URL the document came from, after redirects.
    pub url: &'a str,
    pub version: &'a str,
    pub published: Timestamp,
    pub retrieved_at: Timestamp,
    pub checksum: &'a str,
    /// EPSS only.
    pub model_version: Option<&'a str>,
}

pub enum Entries<'a> {
    Kev(&'a [kev::Entry]),
    Epss(&'a [epss::Row]),
    EndOfLife(&'a [end_of_life::Row]),
}

impl Entries<'_> {
    pub fn len(&self) -> usize {
        match self {
            Self::Kev(entries) => entries.len(),
            Self::Epss(rows) => rows.len(),
            Self::EndOfLife(rows) => rows.len(),
        }
    }
}

/// The source's current snapshot (its newest row).
#[derive(sqlx::FromRow)]
pub struct Current {
    pub checksum: String,
    pub published_us: i64,
}

/// The source's current snapshot; None before the first.
pub async fn current(pool: &PgPool, feed: Feed) -> Result<Option<Current>, Error> {
    Ok(sqlx::query_as(
        "SELECT checksum, floor(extract(epoch FROM published) * 1000000)::bigint AS published_us \
         FROM enrichment.snapshots WHERE source = $1 ORDER BY id DESC LIMIT 1",
    )
    .bind(feed.name())
    .fetch_optional(pool)
    .await?)
}

/// Activates the snapshot in the caller's transaction, which a failed step must roll back. None,
/// writing nothing, when the document is an older snapshot's, so the current one never goes back.
/// `deferred` holds its ledger entry for the caller (the bundle import); None appends it now.
pub async fn activate(
    transaction: &mut PgConnection,
    snapshot: &Snapshot<'_>,
    entries: &Entries<'_>,
    deferred: Option<&mut evidence::Deferred>,
) -> Result<Option<i64>, Error> {
    let count = i32::try_from(entries.len())
        .map_err(|_| Error::Invalid(format!("it has {} entries", entries.len())))?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ($1, $2, $3::timestamptz, $4::timestamptz, $5, $6) \
         ON CONFLICT (source, version, checksum) DO NOTHING RETURNING id",
    )
    .bind(snapshot.feed.name())
    .bind(snapshot.version)
    .bind(snapshot.published.to_string())
    .bind(snapshot.retrieved_at.to_string())
    .bind(snapshot.checksum)
    .bind(count)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(id) = id else {
        return Ok(None);
    };
    match entries {
        Entries::Kev(entries) => {
            let ids: Vec<&str> = entries.iter().map(|entry| entry.cve_id.as_str()).collect();
            let added: Vec<String> = entries
                .iter()
                .map(|entry| entry.added.to_string())
                .collect();
            sqlx::query(
                "INSERT INTO enrichment.kev (snapshot_id, cve_id, date_added) \
                 SELECT $1, e.cve_id, e.added::date FROM unnest($2::text[], $3::text[]) AS e (cve_id, added)",
            )
            .bind(id)
            .bind(ids)
            .bind(added)
            .execute(&mut *transaction)
            .await?;
            sqlx::query("DELETE FROM enrichment.kev WHERE snapshot_id <> $1")
                .bind(id)
                .execute(&mut *transaction)
                .await?;
        }
        Entries::Epss(rows) => {
            let ids: Vec<&str> = rows.iter().map(|row| row.cve_id.as_str()).collect();
            let values: Vec<&str> = rows.iter().map(|row| row.value.as_str()).collect();
            sqlx::query(
                "INSERT INTO enrichment.epss (snapshot_id, cve_id, value) \
                 SELECT $1, e.cve_id, e.value::numeric FROM unnest($2::text[], $3::text[]) AS e (cve_id, value)",
            )
            .bind(id)
            .bind(ids)
            .bind(values)
            .execute(&mut *transaction)
            .await?;
            sqlx::query("DELETE FROM enrichment.epss WHERE snapshot_id <> $1")
                .bind(id)
                .execute(&mut *transaction)
                .await?;
        }
        Entries::EndOfLife(rows) => insert_end_of_life(transaction, id, rows).await?,
    }
    let feed = snapshot.feed.name();
    let mut payload = json!({
        "url": snapshot.url,
        "version": snapshot.version,
        "published": snapshot.published.to_string(),
        "retrieved_at": snapshot.retrieved_at.to_string(),
        "checksum": snapshot.checksum,
        "entries": count,
    });
    if let Some(model_version) = snapshot.model_version {
        payload["model_version"] = json!(model_version);
    }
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
    Ok(Some(id))
}

/// The cycles of snapshot `id`, replacing the older snapshot's.
async fn insert_end_of_life(
    transaction: &mut PgConnection,
    id: i64,
    rows: &[end_of_life::Row],
) -> Result<(), Error> {
    let purls: Vec<&str> = rows.iter().map(|row| row.purl.as_str()).collect();
    let products: Vec<&str> = rows.iter().map(|row| row.product.as_str()).collect();
    let cycles: Vec<&str> = rows.iter().map(|row| row.cycle.as_str()).collect();
    let dates: Vec<Option<String>> = rows
        .iter()
        .map(|row| row.eol_from.map(|date| date.to_string()))
        .collect();
    let is_eol: Vec<bool> = rows.iter().map(|row| row.is_eol).collect();
    sqlx::query(
        "INSERT INTO enrichment.end_of_life (snapshot_id, purl, product, cycle, eol_from, is_eol) \
         SELECT $1, e.purl, e.product, e.cycle, e.eol_from::date, e.is_eol \
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::boolean[]) \
         AS e (purl, product, cycle, eol_from, is_eol)",
    )
    .bind(id)
    .bind(purls)
    .bind(products)
    .bind(cycles)
    .bind(dates)
    .bind(is_eol)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM enrichment.end_of_life WHERE snapshot_id <> $1")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    Ok(())
}
