//! The enumeration's writes: one repository per transaction, each only while the connection keeps
//! the settings that its attempt started with.

use std::time::Duration;

use riverqueue::{Client, database::begin_postgres};
use serde_json::json;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{ACTOR, removal};
use crate::{
    evidence,
    inventory::{
        Error, Failure,
        connector::{ArtifactKind, Item},
        discovery::Cursor,
        packages::Known,
        sbom::Sbom,
    },
};

/// A digest of what an attempt enumerates with: the target and the sealed credential.
const SETTINGS: &str = "SELECT sha256(convert_to(row(c.url, c.auth_type, c.discovery_mode, \
     c.provider, c.repositories, k.key_id, k.ciphertext)::text, 'UTF8')) AS settings \
     FROM inventory.connections c LEFT JOIN inventory.connection_credentials k \
     ON k.connection_id = c.id WHERE c.id = $1";

/// The cursor after a repository without images, in one statement while the settings are `$2`.
fn advance() -> String {
    format!(
        "WITH current AS ({SETTINGS} FOR SHARE OF c) \
         INSERT INTO inventory.enumeration_progress (connection_id, cursor, run) \
         SELECT $1, $3, $4 FROM current WHERE current.settings = $2 \
         ON CONFLICT (connection_id) DO UPDATE SET cursor = EXCLUDED.cursor, run = EXCLUDED.run, \
         updated_at = now() RETURNING 1"
    )
}

/// One enumeration run of a connection, from its first page to its last, across attempts.
pub struct Run<'a> {
    pub connection: Uuid,
    /// The settings digest that the attempt started with.
    pub expected: &'a [u8],
    pub id: Uuid,
    /// What the connection's artifacts are, from its connector.
    pub kind: ArtifactKind,
}

/// What a write found: written, the connection deleted, or its settings changed by an edit.
#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    Yes,
    Gone,
    Changed,
}

/// Where the enumeration stands after a repository.
pub enum After {
    /// More to read from this cursor.
    Resume(Cursor),
    /// The last page is done: status `ok`, progress cleared.
    Done,
    /// The last page is done with listed repositories missing: progress cleared, and the status
    /// is the failure that the job records next.
    Missing,
}

/// The settings digest of a connection; None when it was deleted.
pub async fn settings(pool: &PgPool, id: Uuid) -> Result<Option<Vec<u8>>, Error> {
    Ok(sqlx::query_scalar(SETTINGS)
        .bind(id)
        .fetch_optional(pool)
        .await?)
}

/// Locks the connection row, so an edit or a delete waits, and compares its settings with
/// `expected`; None compares nothing.
async fn current(
    transaction: &mut PgConnection,
    id: Uuid,
    expected: Option<&[u8]>,
) -> Result<Written, Error> {
    let now: Option<Vec<u8>> =
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("{SETTINGS} FOR SHARE OF c")))
            .bind(id)
            .fetch_optional(transaction)
            .await?;
    Ok(match now {
        None => Written::Gone,
        Some(now) if expected.is_none_or(|expected| expected == now.as_slice()) => Written::Yes,
        Some(_) => Written::Changed,
    })
}

/// The stored cursor and its run; a new run from the first page when there is none.
pub async fn cursor(pool: &PgPool, id: Uuid) -> Result<(Cursor, Uuid), Error> {
    let stored: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT cursor, run FROM inventory.enumeration_progress WHERE connection_id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(match stored {
        Some((text, Some(run))) => (serde_json::from_str(&text).unwrap_or_default(), run),
        _ => (Cursor::default(), Uuid::now_v7()),
    })
}

/// Version -> digest of the present artifacts of one package, so a connector that measures digests
/// measures only new versions.
pub async fn known(pool: &PgPool, connection: Uuid, repository: &str) -> Result<Known, Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT version, digest FROM inventory.artifacts WHERE connection_id = $1 \
         AND repository = $2 AND removed_at IS NULL AND version IS NOT NULL",
    )
    .bind(connection)
    .bind(repository)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Commits one repository's images, their SBOM jobs and where the enumeration goes on after it.
pub async fn repository(
    pool: &PgPool,
    queue: &Client,
    run: &Run<'_>,
    repository: &str,
    images: &[Item],
    after: After,
) -> Result<Written, Error> {
    // NOTE: most repositories of a large catalog have no image; one round trip each keeps it fast.
    if images.is_empty()
        && let After::Resume(next) = &after
    {
        let text = serde_json::to_string(next).map_err(Error::Json)?;
        let written: Option<i32> = sqlx::query_scalar(sqlx::AssertSqlSafe(advance()))
            .bind(run.connection)
            .bind(run.expected)
            .bind(text)
            .bind(run.id)
            .fetch_optional(pool)
            .await?;
        return Ok(match written {
            Some(_) => Written::Yes,
            None if settings(pool, run.connection).await?.is_none() => Written::Gone,
            None => Written::Changed,
        });
    }
    let id = run.connection;
    let mut transaction = begin_postgres(pool).await?;
    let found = current(&mut transaction, id, Some(run.expected)).await?;
    if found != Written::Yes {
        return Ok(found);
    }
    for image in images {
        record_image(&mut transaction, queue, run, repository, image).await?;
    }
    if !images.is_empty() {
        removal::visit(&mut transaction, run, repository).await?;
        let digests: Vec<&str> = images.iter().map(|image| image.digest.as_str()).collect();
        removal::unlisted(&mut transaction, id, repository, &digests).await?;
    }
    let done = matches!(after, After::Done);
    match after {
        After::Resume(next) => {
            let text = serde_json::to_string(&next).map_err(Error::Json)?;
            sqlx::query(
                "INSERT INTO inventory.enumeration_progress (connection_id, cursor, run) \
                 VALUES ($1, $2, $3) ON CONFLICT (connection_id) DO UPDATE \
                 SET cursor = EXCLUDED.cursor, run = EXCLUDED.run, updated_at = now()",
            )
            .bind(id)
            .bind(text)
            .bind(run.id)
            .execute(&mut *transaction)
            .await?;
        }
        After::Done | After::Missing => {
            sqlx::query("DELETE FROM inventory.enumeration_progress WHERE connection_id = $1")
                .bind(id)
                .execute(&mut *transaction)
                .await?;
            // A run that reports missing listed repositories marks nothing by its visits.
            if done {
                removal::unvisited(&mut transaction, run).await?;
            } else {
                removal::forget(&mut transaction, id).await?;
            }
        }
    }
    if done {
        sqlx::query(
            "UPDATE inventory.connections SET status = 'ok', last_success_at = now(), \
             last_error_code = NULL, last_error_message = NULL, last_error_at = NULL, \
             next_retry_at = NULL WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(Written::Yes)
}

/// The connection shows the error and the next retry; a later success clears them.
pub async fn failure(
    pool: &PgPool,
    id: Uuid,
    expected: Option<&[u8]>,
    failure: &Failure,
    wait: Duration,
) -> Result<Written, Error> {
    let mut transaction = pool.begin().await?;
    let found = current(&mut transaction, id, expected).await?;
    if found != Written::Yes {
        return Ok(found);
    }
    sqlx::query(
        "UPDATE inventory.connections SET status = 'failing', last_error_code = $2, \
         last_error_message = $3, last_error_at = now(), \
         next_retry_at = now() + make_interval(secs => $4) WHERE id = $1",
    )
    .bind(id)
    .bind(failure.code.to_string())
    .bind(&failure.message)
    .bind(wait.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Written::Yes)
}

/// Upserts one image or package version; a new or returned artifact gets an `artifact.discovered` entry, and one
/// without a `done` SBOM gets an SBOM job (unique per artifact while not finalised).
async fn record_image(
    transaction: &mut Transaction<'static, Postgres>,
    queue: &Client,
    run: &Run<'_>,
    repository: &str,
    image: &Item,
) -> Result<(), Error> {
    let connection_id = run.connection;
    // The CTE reads the row as it was before the upsert, so a returned digest is known.
    let inserted: Option<(Uuid, bool, bool)> = sqlx::query_as(
        "WITH previous AS (SELECT removed_at FROM inventory.artifacts WHERE connection_id = $2 \
         AND repository = $3 AND digest = $4) \
         INSERT INTO inventory.artifacts (id, connection_id, artifact_type, ecosystem, version, \
         repository, digest, tags, discovered_at) VALUES ($1, $2, $6, $7, $8, $3, $4, $5, now()) \
         ON CONFLICT (connection_id, repository, digest) DO UPDATE SET tags = EXCLUDED.tags, \
         removed_at = NULL WHERE inventory.artifacts.tags IS DISTINCT FROM EXCLUDED.tags \
         OR inventory.artifacts.removed_at IS NOT NULL \
         RETURNING id, (xmax = 0) AS inserted, \
         coalesce((SELECT removed_at IS NOT NULL FROM previous), false) AS returned",
    )
    .bind(Uuid::now_v7())
    .bind(connection_id)
    .bind(repository)
    .bind(&image.digest)
    .bind(&image.tags)
    .bind(run.kind.artifact_type)
    .bind(run.kind.ecosystem)
    .bind(&image.version)
    .fetch_optional(&mut **transaction)
    .await?;
    if let Some((id, inserted, returned)) = inserted
        && (inserted || returned)
    {
        let fact = evidence::Fact {
            entry_type: "artifact.discovered",
            subject: format!("artifact:{id}"),
            payload: json!({
                "id": id,
                "connection_id": connection_id,
                "artifact_type": run.kind.artifact_type,
                "ecosystem": run.kind.ecosystem,
                "repository": repository,
                "version": image.version,
                "digest": image.digest,
                "tags": image.tags,
            }),
            payload_digest: None,
            tool_versions: json!({}),
            actor: ACTOR,
        };
        evidence::append(transaction, &fact).await?;
    }
    let without_sbom: Option<Uuid> = sqlx::query_scalar(
        "SELECT a.id FROM inventory.artifacts a WHERE a.connection_id = $1 AND a.repository = $2 \
         AND a.digest = $3 AND NOT EXISTS (SELECT 1 FROM inventory.sboms s \
         WHERE s.artifact_id = a.id AND s.status = 'done')",
    )
    .bind(connection_id)
    .bind(repository)
    .bind(&image.digest)
    .fetch_optional(&mut **transaction)
    .await?;
    if let Some(artifact_id) = without_sbom {
        queue
            .insert(Sbom { artifact_id })
            .tx(&mut *transaction)
            .await?;
    }
    Ok(())
}
