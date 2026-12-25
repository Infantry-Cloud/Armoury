//! The Packages tab's read: the distinct packages of the stored SBOM, in keyset pages.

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
