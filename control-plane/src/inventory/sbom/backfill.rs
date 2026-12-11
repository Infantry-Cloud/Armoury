//! The start's backfill of match keys (Story 4.2): each SBOM stored before them is read from the
//! object store once and indexed; until then a re-evaluation selects it.

use std::{collections::HashSet, time::Duration};

use sqlx::PgPool;
use uuid::Uuid;

use super::syft::parse;
use crate::{blob, inventory::Error};

/// How long the backfill waits after a failure before it tries the SBOMs left again.
const RETRY: Duration = Duration::from_secs(60);

/// Indexes every `done` SBOM without match keys; retries the ones that fail to load until none is
/// left. One that is not a `syft-json` document stays unindexed, so every re-evaluation selects it.
pub async fn index_missing_keys(pool: PgPool, blob: blob::Store) {
    let mut unreadable = HashSet::new();
    loop {
        match index(&pool, &blob, &mut unreadable).await {
            Ok((indexed, 0)) => {
                tracing::info!(indexed, "match keys indexed for the SBOMs without them");
                return;
            }
            Ok((indexed, failed)) => {
                tracing::warn!(indexed, failed, retry_in = ?RETRY, "indexing match keys failed for some SBOMs; trying them again");
            }
            Err(error) => {
                tracing::warn!(%error, retry_in = ?RETRY, "indexing match keys failed; trying again");
            }
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// The counts of SBOMs indexed and failed; an unreadable one joins `unreadable` and is not tried again.
async fn index(
    pool: &PgPool,
    blob: &blob::Store,
    unreadable: &mut HashSet<Uuid>,
) -> Result<(usize, usize), Error> {
    let missing: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT s.artifact_id, s.object_key FROM inventory.sboms s WHERE s.status = 'done' \
         AND NOT EXISTS (SELECT 1 FROM inventory.sbom_match_keys k WHERE k.artifact_id = s.artifact_id) \
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await?;
    let (mut indexed, mut failed) = (0, 0);
    for (id, key) in missing {
        if unreadable.contains(&id) {
            continue;
        }
        match keys_of(blob, &key).await {
            Ok(keys) => {
                // A new SBOM stored meanwhile wrote its own keys; this one is then skipped.
                sqlx::query(
                    "INSERT INTO inventory.sbom_match_keys (artifact_id, keys) SELECT $1, $2 \
                     WHERE EXISTS (SELECT 1 FROM inventory.sboms WHERE artifact_id = $1 \
                     AND object_key = $3) ON CONFLICT (artifact_id) DO NOTHING",
                )
                .bind(id)
                .bind(&keys)
                .bind(&key)
                .execute(pool)
                .await?;
                indexed += 1;
            }
            Err(Error::Json(error)) => {
                tracing::warn!(artifact_id = %id, key, %error, "a stored SBOM has no readable packages; re-evaluations always select it");
                unreadable.insert(id);
            }
            Err(error) => {
                tracing::warn!(artifact_id = %id, key, %error, "reading a stored SBOM for its match keys failed");
                failed += 1;
            }
        }
    }
    Ok((indexed, failed))
}

async fn keys_of(blob: &blob::Store, key: &str) -> Result<Vec<String>, Error> {
    let bytes = blob.get_content(key).await?;
    Ok(parse(bytes)?.keys)
}
