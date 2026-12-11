//! The SBOM job's rows: the artifact it reads, a `done` SBOM with its packages and ledger entry in
//! one transaction, the `sbom_failed` reason and the `unsupported` gap.

use jiff::Timestamp;
use riverqueue::{Client, database::begin_postgres};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{ACTOR, syft::Package};
use crate::{evidence, inventory::Error, scan::Scan};

/// The artifact as the job needs it; `done` when it has a stored SBOM already, `removed` when the
/// registry no longer lists its digest (no tag points at it).
#[derive(sqlx::FromRow)]
pub struct Artifact {
    pub id: Uuid,
    pub connection_id: Option<Uuid>,
    pub repository: String,
    pub digest: String,
    pub artifact_type: String,
    /// A package's version; None for an image.
    pub version: Option<String>,
    /// A registry artifact's media type; None for a package or an unread manifest.
    pub media_type: Option<String>,
    pub done: bool,
    pub removed: bool,
}

pub async fn artifact(pool: &PgPool, id: Uuid) -> Result<Option<Artifact>, Error> {
    Ok(sqlx::query_as(
        "SELECT a.id, a.connection_id, a.repository, a.digest, a.artifact_type, a.version, \
         a.media_type, \
         coalesce(s.status = 'done', false) AS done, a.removed_at IS NOT NULL AS removed \
         FROM inventory.artifacts a LEFT JOIN inventory.sboms s ON s.artifact_id = a.id \
         WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// A stored SBOM, as `done` records it.
pub struct Done<'a> {
    /// The content-addressed object key.
    pub key: &'a str,
    pub syft_version: &'a str,
    pub packages: &'a [Package],
    pub keys: &'a [String],
    pub caveats: &'a [String],
    pub built_at: Option<Timestamp>,
    pub direct_count: Option<i32>,
}

/// The SBOM `done` (a failure reason cleared), its packages and match keys replaced,
/// `sbom.generated` and the artifact's scan job (unique while not finalised).
pub async fn done(
    pool: &PgPool,
    queue: &Client,
    artifact: &Artifact,
    sbom: &Done<'_>,
) -> Result<(), Error> {
    let (key, syft_version, packages, caveats) =
        (sbom.key, sbom.syft_version, sbom.packages, sbom.caveats);
    let digest = key.replacen("sha256/", "sha256:", 1);
    let count = i32::try_from(packages.len()).unwrap_or(i32::MAX);
    let mut transaction = begin_postgres(pool).await?;
    sqlx::query(
        "INSERT INTO inventory.sboms (artifact_id, status, object_key, sbom_digest, syft_version, \
         package_count, caveats, generated_at, built_at, direct_count) \
         VALUES ($1, 'done', $2, $3, $4, $5, $6, now(), $7::timestamptz, $8) \
         ON CONFLICT (artifact_id) DO UPDATE SET status = 'done', object_key = EXCLUDED.object_key, \
         sbom_digest = EXCLUDED.sbom_digest, syft_version = EXCLUDED.syft_version, \
         package_count = EXCLUDED.package_count, caveats = EXCLUDED.caveats, \
         generated_at = EXCLUDED.generated_at, built_at = EXCLUDED.built_at, \
         direct_count = EXCLUDED.direct_count, failure_reason = NULL, failed_at = NULL",
    )
    .bind(artifact.id)
    .bind(key)
    .bind(&digest)
    .bind(syft_version)
    .bind(count)
    .bind(caveats)
    .bind(sbom.built_at.map(|at| at.to_string()))
    .bind(sbom.direct_count)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM inventory.sbom_packages WHERE artifact_id = $1")
        .bind(artifact.id)
        .execute(&mut *transaction)
        .await?;
    let column = |field: fn(&Package) -> Option<&str>| -> Vec<Option<&str>> {
        packages.iter().map(field).collect()
    };
    sqlx::query(
        "INSERT INTO inventory.sbom_packages (artifact_id, name, version, package_type, purl) \
         SELECT $1, * FROM unnest($2::text[], $3::text[], $4::text[], $5::text[])",
    )
    .bind(artifact.id)
    .bind(column(|package| Some(&package.name)))
    .bind(column(|package| Some(&package.version)))
    .bind(column(|package| Some(&package.package_type)))
    .bind(column(|package| package.purl.as_deref()))
    .execute(&mut *transaction)
    .await?;
    write_keys(&mut transaction, artifact.id, sbom.keys).await?;
    let fact = evidence::Fact {
        entry_type: "sbom.generated",
        subject: format!("artifact:{}", artifact.id),
        payload: json!({
            "artifact_id": artifact.id,
            "digest": artifact.digest,
            "object_key": key,
            "package_count": count,
            "caveats": caveats,
        }),
        payload_digest: Some(digest),
        tool_versions: json!({ "syft": syft_version }),
        actor: ACTOR,
    };
    evidence::append(&mut transaction, &fact).await?;
    queue
        .insert(Scan {
            artifact_id: artifact.id,
        })
        .tx(&mut transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// The SBOM's match keys (Story 4.2), replaced.
pub async fn write_keys(
    connection: &mut sqlx::PgConnection,
    id: Uuid,
    keys: &[String],
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO inventory.sbom_match_keys (artifact_id, keys) VALUES ($1, $2) \
         ON CONFLICT (artifact_id) DO UPDATE SET keys = EXCLUDED.keys",
    )
    .bind(id)
    .bind(keys)
    .execute(connection)
    .await?;
    Ok(())
}

/// Marks the artifact `sbom_failed` with `reason`; never a `done` SBOM. `failed_at` is when this
/// reason first showed, so an hourly retry with the same reason writes no history version.
pub async fn failed(pool: &PgPool, id: Uuid, reason: &str) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO inventory.sboms (artifact_id, status, failure_reason, failed_at) \
         VALUES ($1, 'sbom_failed', $2, now()) ON CONFLICT (artifact_id) DO UPDATE \
         SET status = 'sbom_failed', failure_reason = EXCLUDED.failure_reason, \
         failed_at = EXCLUDED.failed_at WHERE inventory.sboms.status <> 'done' \
         AND inventory.sboms.failure_reason IS DISTINCT FROM EXCLUDED.failure_reason",
    )
    .bind(id)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}

/// Marks the artifact `unsupported`: Syft cannot catalogue `media_type`, so it is a coverage gap
/// that no retry closes. `failed_at` is when it first showed.
pub async fn unsupported(pool: &PgPool, id: Uuid, media_type: &str) -> Result<(), Error> {
    let reason = format!("Armoury cannot check this type of software yet ({media_type})");
    sqlx::query(
        "INSERT INTO inventory.sboms (artifact_id, status, failure_reason, failed_at) \
         VALUES ($1, 'unsupported', $2, now()) ON CONFLICT (artifact_id) DO UPDATE \
         SET status = 'unsupported', failure_reason = EXCLUDED.failure_reason, \
         failed_at = EXCLUDED.failed_at WHERE inventory.sboms.status <> 'done' \
         AND (inventory.sboms.status, inventory.sboms.failure_reason) \
         IS DISTINCT FROM (EXCLUDED.status, EXCLUDED.failure_reason)",
    )
    .bind(id)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}
