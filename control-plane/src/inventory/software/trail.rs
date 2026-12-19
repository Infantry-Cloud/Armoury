//! The detail tabs' reads: the distinct packages of the stored SBOM and the ledger entries about
//! the artifact (its audit trail), each in keyset pages.

use std::collections::HashMap;

use sqlx::PgConnection;
use uuid::Uuid;

use crate::inventory::Error;

/// Where a packages page starts: the last package of the previous page (purl `""` when none).
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PackageAfter {
    pub name: String,
    pub version: String,
    pub package_type: String,
    pub purl: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub package_type: String,
    pub purl: String,
}

/// The SBOM's packages, one per name, version, type and purl: an image can hold the same package
/// in two places, and a page boundary must not split such twins.
const DISTINCT: &str = "WITH distinct_packages AS (SELECT DISTINCT name, version, package_type, \
     coalesce(purl, '') AS purl FROM inventory.sbom_packages WHERE artifact_id = $1) ";

/// One page of packages after `after` and their total.
pub async fn packages(
    connection: &mut PgConnection,
    id: Uuid,
    after: Option<&PackageAfter>,
    limit: i64,
) -> Result<(Vec<Package>, i64), Error> {
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "{DISTINCT}SELECT count(*) FROM distinct_packages"
    )))
    .bind(id)
    .fetch_one(&mut *connection)
    .await?;
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DISTINCT}SELECT * FROM distinct_packages WHERE $2::text IS NULL \
         OR (name, version, package_type, purl) > ($2, $3, $4, $5) \
         ORDER BY name, version, package_type, purl LIMIT $6"
    )))
    .bind(id)
    .bind(after.map(|after| after.name.as_str()))
    .bind(after.map(|after| after.version.as_str()))
    .bind(after.map(|after| after.package_type.as_str()))
    .bind(after.map(|after| after.purl.as_str()))
    .bind(limit)
    .fetch_all(connection)
    .await?;
    Ok((rows, total))
}

/// The purl and version of every distinct package of the stored SBOM, unordered (the end-of-life counts).
pub async fn all_packages(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Vec<(String, String)>, Error> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DISTINCT}SELECT purl, version FROM distinct_packages"
    )))
    .bind(id)
    .fetch_all(connection)
    .await?)
}

/// Where an audit-trail page starts: the last entry of the previous page.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EntryAfter {
    pub recorded_us: i64,
    pub seq: i64,
}

impl EntryAfter {
    /// A forged time outside what a ledger entry can hold would make Postgres fail the read.
    pub fn in_range(&self) -> bool {
        jiff::Timestamp::from_microsecond(self.recorded_us)
            .is_ok_and(|recorded| recorded >= jiff::Timestamp::UNIX_EPOCH)
    }
}

/// One ledger entry; `actor` is the user name a check request recorded, else `armoury`.
#[derive(Debug, sqlx::FromRow)]
pub struct Entry {
    pub id: Uuid,
    pub seq: i64,
    pub recorded_us: i64,
    pub entry_type: String,
    pub actor: String,
    pub tool_versions: String,
    pub finding_count: Option<i64>,
}

impl Entry {
    /// The tool versions as text; a non-text value keeps its JSON form.
    pub fn tool_versions(&self) -> Result<HashMap<String, String>, Error> {
        let values: HashMap<String, serde_json::Value> =
            serde_json::from_str(&self.tool_versions).map_err(Error::Json)?;
        Ok(values
            .into_iter()
            .map(|(name, value)| match value {
                serde_json::Value::String(text) => (name, text),
                other => (name, other.to_string()),
            })
            .collect())
    }
}

/// One page of the entries whose subject is the artifact, newest first, and their total.
pub async fn entries(
    connection: &mut PgConnection,
    id: Uuid,
    after: Option<&EntryAfter>,
    limit: i64,
) -> Result<(Vec<Entry>, i64), Error> {
    let subject = format!("artifact:{id}");
    let total = sqlx::query_scalar("SELECT count(*) FROM evidence.ledger WHERE subject = $1")
        .bind(&subject)
        .fetch_one(&mut *connection)
        .await?;
    let rows = sqlx::query_as(
        "SELECT id, seq, floor(extract(epoch FROM recorded_at) * 1000000)::bigint AS recorded_us, \
         entry_type, CASE WHEN actor LIKE 'user:%' \
         THEN coalesce(payload->>'user_name', substr(actor, 6)) ELSE 'armoury' END AS actor, \
         tool_versions::text AS tool_versions, \
         CASE WHEN jsonb_typeof(payload->'finding_count') = 'number' \
         THEN (payload->>'finding_count')::bigint END AS finding_count \
         FROM evidence.ledger WHERE subject = $1 AND ($2::bigint IS NULL \
         OR (recorded_at, seq) < ('epoch'::timestamptz + $2 * interval '1 microsecond', $3)) \
         ORDER BY recorded_at DESC, seq DESC LIMIT $4",
    )
    .bind(&subject)
    .bind(after.map(|after| after.recorded_us))
    .bind(after.map(|after| after.seq))
    .bind(limit)
    .fetch_all(connection)
    .await?;
    Ok((rows, total))
}
