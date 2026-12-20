//! One check's result: the artifact's current row in `inventory.signature_checks` and its
//! `artifact.signature_checked` ledger entry, written together.

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{ACTOR, outcome::State};
use crate::{evidence, inventory::Error};

/// One check's result, as stored and ledgered.
pub struct Checked<'a> {
    pub state: State,
    pub signer: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub policy_version: i64,
    pub cosign_version: Option<&'a str>,
}

/// The artifact's row and its entry in one transaction; a result of an older policy version than
/// the stored one is dropped, so checks that finish out of order never show an old one.
pub async fn record(
    pool: &PgPool,
    id: Uuid,
    digest: &str,
    result: &Checked<'_>,
) -> Result<(), Error> {
    let cosign = result.cosign_version.unwrap_or("unknown");
    let mut transaction = pool.begin().await?;
    let written: Option<String> = sqlx::query_scalar(
        "INSERT INTO inventory.signature_checks (artifact_id, state, signer, policy_version, \
         cosign_version, checked_at, reason) VALUES ($1, $2, $3, $4, $5, now(), $6) \
         ON CONFLICT (artifact_id) DO UPDATE SET state = EXCLUDED.state, signer = EXCLUDED.signer, \
         policy_version = EXCLUDED.policy_version, cosign_version = EXCLUDED.cosign_version, \
         checked_at = EXCLUDED.checked_at, reason = EXCLUDED.reason \
         WHERE inventory.signature_checks.policy_version <= EXCLUDED.policy_version \
         RETURNING to_json(checked_at)#>>'{}'",
    )
    .bind(id)
    .bind(result.state.name())
    .bind(result.signer)
    .bind(result.policy_version)
    .bind(cosign)
    .bind(result.reason)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(checked_at) = written else {
        return Ok(());
    };
    let fact = evidence::Fact {
        entry_type: "artifact.signature_checked",
        subject: format!("artifact:{id}"),
        payload: json!({
            "artifact_id": id,
            "digest": digest,
            "state": result.state.name(),
            "signer": result.signer,
            "policy_version": result.policy_version,
            "checked_at": checked_at,
            "reason": result.reason,
        }),
        payload_digest: None,
        tool_versions: json!({ "cosign": cosign }),
        actor: ACTOR,
    };
    evidence::append(&mut transaction, &fact).await?;
    transaction.commit().await?;
    Ok(())
}
