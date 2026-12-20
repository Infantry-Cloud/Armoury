//! The Signed result of one artifact (D2), read at answer time: a type out of scope is
//! `not_checked`, an empty policy `no_policy`, no check under the current version `pending`, else
//! the stored check with its signer, versions, time and reason.

use armoury_httpapi::models;
use sqlx::PgConnection;
use uuid::Uuid;

use super::at;
use crate::inventory::{Error, signatures::in_scope};

#[derive(sqlx::FromRow)]
struct Read {
    artifact_type: String,
    media_type: Option<String>,
    policy_version: Option<i64>,
    signers: Option<i32>,
    state: Option<String>,
    signer: Option<String>,
    checked_version: Option<i64>,
    cosign_version: Option<String>,
    checked_us: Option<i64>,
    reason: Option<String>,
}

/// The artifact's `signature`; None for an artifact that does not exist.
pub async fn read(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<models::ArtifactSignature>, Error> {
    let found: Option<Read> = sqlx::query_as(
        "SELECT a.artifact_type, a.media_type, p.version AS policy_version, \
         jsonb_array_length(p.signers) AS signers, c.state, c.signer, \
         c.policy_version AS checked_version, c.cosign_version, \
         floor(extract(epoch FROM c.checked_at) * 1000000)::bigint AS checked_us, c.reason \
         FROM inventory.artifacts a \
         LEFT JOIN LATERAL (SELECT version, signers FROM inventory.signature_policies \
         ORDER BY version DESC LIMIT 1) p ON true \
         LEFT JOIN inventory.signature_checks c ON c.artifact_id = a.id WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(connection)
    .await?;
    found.map(shown).transpose()
}

fn shown(found: Read) -> Result<models::ArtifactSignature, Error> {
    let only = |state: &str| Ok(models::ArtifactSignature::new(state.to_owned()));
    if !in_scope(&found.artifact_type, found.media_type.as_deref()) {
        return only("not_checked");
    }
    let (Some(version), Some(1..)) = (found.policy_version, found.signers) else {
        return only("no_policy");
    };
    let (Some(state), true) = (found.state, found.checked_version == Some(version)) else {
        return only("pending");
    };
    let mut signature = models::ArtifactSignature::new(state);
    signature.signer = found.signer;
    signature.policy_version = found.checked_version;
    signature.cosign_version = found.cosign_version;
    signature.checked_at = at(found.checked_us)?;
    signature.reason = found.reason;
    Ok(signature)
}
