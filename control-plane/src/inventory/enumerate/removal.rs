//! Digests no longer listed by the registry (no tag points at them): `removed_at` and an
//! `artifact.removed` entry each, in the transaction of the repository that answered without them
//! or of the run's end. Nothing is deleted.

use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{ACTOR, record::Run};
use crate::{evidence, inventory::Error};

/// A marked artifact: id, artifact type, repository, digest, and a package's ecosystem and version.
type Removed = (Uuid, String, String, String, Option<String>, Option<String>);

/// The run saw `repository` with images.
pub async fn visit(
    transaction: &mut PgConnection,
    run: &Run<'_>,
    repository: &str,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO inventory.repository_visits (connection_id, run, repository) \
         VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(run.connection)
    .bind(run.id)
    .bind(repository)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Marks the present artifacts of `repository` whose digest it no longer lists.
pub async fn unlisted(
    transaction: &mut PgConnection,
    connection: Uuid,
    repository: &str,
    digests: &[&str],
) -> Result<(), Error> {
    let removed: Vec<Removed> = sqlx::query_as(
        "UPDATE inventory.artifacts SET removed_at = now() WHERE connection_id = $1 \
         AND repository = $2 AND removed_at IS NULL AND digest <> ALL($3) \
         RETURNING id, artifact_type, repository, digest, ecosystem, version",
    )
    .bind(connection)
    .bind(repository)
    .bind(digests)
    .fetch_all(&mut *transaction)
    .await?;
    record(transaction, connection, removed).await
}

/// At the end of a run without failure: marks the present artifacts of every repository that the
/// run did not see with images, then forgets the connection's visits.
pub async fn unvisited(transaction: &mut PgConnection, run: &Run<'_>) -> Result<(), Error> {
    let removed: Vec<Removed> = sqlx::query_as(
        "UPDATE inventory.artifacts a SET removed_at = now() WHERE a.connection_id = $1 \
         AND a.removed_at IS NULL AND NOT EXISTS (SELECT 1 FROM inventory.repository_visits v \
         WHERE v.connection_id = $1 AND v.run = $2 AND v.repository = a.repository) \
         RETURNING a.id, a.artifact_type, a.repository, a.digest, a.ecosystem, a.version",
    )
    .bind(run.connection)
    .bind(run.id)
    .fetch_all(&mut *transaction)
    .await?;
    record(transaction, run.connection, removed).await?;
    forget(transaction, run.connection).await
}

/// Drops the visits of every run of the connection, once a run has ended.
pub async fn forget(transaction: &mut PgConnection, connection: Uuid) -> Result<(), Error> {
    sqlx::query("DELETE FROM inventory.repository_visits WHERE connection_id = $1")
        .bind(connection)
        .execute(transaction)
        .await?;
    Ok(())
}

async fn record(
    transaction: &mut PgConnection,
    connection: Uuid,
    removed: Vec<Removed>,
) -> Result<(), Error> {
    for (id, artifact_type, repository, digest, ecosystem, version) in removed {
        let fact = evidence::Fact {
            entry_type: "artifact.removed",
            subject: format!("artifact:{id}"),
            payload: json!({
                "id": id,
                "connection_id": connection,
                "artifact_type": artifact_type,
                "repository": repository,
                "digest": digest,
                "ecosystem": ecosystem,
                "version": version,
            }),
            payload_digest: None,
            tool_versions: json!({}),
            actor: ACTOR,
        };
        evidence::append(transaction, &fact).await?;
    }
    Ok(())
}
