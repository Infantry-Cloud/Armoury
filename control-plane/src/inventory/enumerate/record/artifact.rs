//! One enumerated artifact's writes: its row (reclassified when its media type is first read), its
//! `artifact.discovered` entry, its SBOM job and, at its first discovery, its signature check.

use riverqueue::Client;
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::Run;
use crate::{
    evidence,
    inventory::{
        Error, connector::Item, enumerate::ACTOR, registry::media, sbom::Sbom, signatures,
    },
    scan::Scan,
};

/// Upserts one registry artifact or package version; a new or returned artifact gets an
/// `artifact.discovered` entry, and one without a `done` or `unsupported` SBOM gets an SBOM job
/// (unique per artifact while not finalised).
pub async fn record(
    transaction: &mut Transaction<'static, Postgres>,
    queue: &Client,
    run: &Run<'_>,
    repository: &str,
    item: &Item,
) -> Result<(), Error> {
    let connection_id = run.connection;
    let artifact_type = match item.media_type.as_deref() {
        Some(media_type) if !media::is_image(media_type) => "oci_artifact",
        _ => run.kind.artifact_type,
    };
    // The CTE reads the row as it was before the upsert, so a returned digest is known. A media
    // type read for the first time reclassifies the row in place; an unreadable one keeps it.
    let inserted: Option<(Uuid, bool, bool, String, Option<String>)> = sqlx::query_as(
        "WITH previous AS (SELECT removed_at FROM inventory.artifacts WHERE connection_id = $2 \
         AND repository = $3 AND digest = $4) \
         INSERT INTO inventory.artifacts (id, connection_id, artifact_type, ecosystem, version, \
         repository, digest, tags, media_type, discovered_at) \
         VALUES ($1, $2, $6, $7, $8, $3, $4, $5, $9, now()) \
         ON CONFLICT (connection_id, repository, digest) DO UPDATE SET tags = EXCLUDED.tags, \
         removed_at = NULL, \
         artifact_type = CASE WHEN EXCLUDED.media_type IS NULL \
         THEN inventory.artifacts.artifact_type ELSE EXCLUDED.artifact_type END, \
         media_type = coalesce(EXCLUDED.media_type, inventory.artifacts.media_type) \
         WHERE inventory.artifacts.tags IS DISTINCT FROM EXCLUDED.tags \
         OR inventory.artifacts.removed_at IS NOT NULL \
         OR (EXCLUDED.media_type IS NOT NULL \
         AND inventory.artifacts.media_type IS DISTINCT FROM EXCLUDED.media_type) \
         RETURNING id, (xmax = 0) AS inserted, \
         coalesce((SELECT removed_at IS NOT NULL FROM previous), false) AS returned, \
         artifact_type, media_type",
    )
    .bind(Uuid::now_v7())
    .bind(connection_id)
    .bind(repository)
    .bind(&item.digest)
    .bind(&item.tags)
    .bind(artifact_type)
    .bind(run.kind.ecosystem)
    .bind(&item.version)
    .bind(&item.media_type)
    .fetch_optional(&mut **transaction)
    .await?;
    // The entry records the row as stored: a returned digest whose manifest is now unreadable
    // keeps its earlier type.
    if let Some((id, inserted, returned, artifact_type, media_type)) = inserted
        && (inserted || returned)
    {
        let fact = evidence::Fact {
            entry_type: "artifact.discovered",
            subject: format!("artifact:{id}"),
            payload: json!({
                "id": id,
                "connection_id": connection_id,
                "artifact_type": artifact_type,
                "ecosystem": run.kind.ecosystem,
                "repository": repository,
                "version": item.version,
                "digest": item.digest,
                "tags": item.tags,
                "media_type": media_type,
            }),
            payload_digest: None,
            tool_versions: json!({}),
            actor: ACTOR,
        };
        evidence::append(transaction, &fact).await?;
        // After the append: it holds the chain lock, which a policy change takes before it reads.
        // A returned digest is checked again: a policy change skipped it while it was removed.
        let media_type = media_type.as_deref();
        signatures::enqueue(transaction, queue, id, &artifact_type, media_type).await?;
        if returned {
            // A re-evaluation leaves removed software out (Story 4.15); without a stored SBOM the job ends.
            queue
                .insert(Scan { artifact_id: id })
                .tx(&mut *transaction)
                .await?;
        }
    }
    // ponytail: `unsupported` is final; a Syft upgrade that catalogues a new type needs a re-check
    // of those rows (a migration that deletes their `unsupported` SBOMs).
    let without_sbom: Option<Uuid> = sqlx::query_scalar(
        "SELECT a.id FROM inventory.artifacts a WHERE a.connection_id = $1 AND a.repository = $2 \
         AND a.digest = $3 AND NOT EXISTS (SELECT 1 FROM inventory.sboms s \
         WHERE s.artifact_id = a.id AND s.status IN ('done', 'unsupported'))",
    )
    .bind(connection_id)
    .bind(repository)
    .bind(&item.digest)
    .fetch_optional(&mut **transaction)
    .await?;
    if let Some(artifact_id) = without_sbom {
        queue
            .insert(Sbom {
                artifact_id,
                recheck: false,
            })
            .tx(&mut *transaction)
            .await?;
    }
    Ok(())
}
