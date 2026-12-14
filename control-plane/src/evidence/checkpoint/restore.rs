//! `armoury ledger record-restore`: a database restore looks like a removed tail, so the operator
//! records it, naming the lost outside checkpoint and the restored head, before a new checkpoint.

use serde_json::json;

use super::{
    CHAIN_LOCK, Checkpoints, Outcome, RESTORE_RECORDED, outside,
    statement::{Head, matches},
};
use crate::evidence::{Error, Fact, append, verify::checkpoints::stored_at};

const ACTOR: &str = "operator:record-restore";

impl Checkpoints {
    /// Appends `ledger.restore_recorded` and signs a checkpoint of it, without the continuity
    /// check; refused when the ledger holds the head of the newest outside checkpoint.
    pub async fn record_restore(&self, reason: &str) -> Result<Outcome, Error> {
        if reason.trim().is_empty() {
            return Err(Error::Refused(
                "a restore needs its reason (--reason <text>)".to_owned(),
            ));
        }
        self.ensure_key_entry().await?;
        let outside = outside::read(&self.seal.store).await?;
        let Some(lost) = self.verified_newest(&outside).await? else {
            return Err(Error::Refused(
                "no checkpoint is kept outside the database, so no restore can be recorded"
                    .to_owned(),
            ));
        };
        let lost_head = &lost.statement.head;
        let mut transaction = self.pool.begin().await?;
        let stored = stored_at(&mut transaction, lost_head.seq).await?;
        if matches(lost_head, stored.as_ref()).is_ok() {
            return Err(Error::Refused(
                "the ledger holds the head of the newest checkpoint kept outside the database: \
                 there is no restore to record"
                    .to_owned(),
            ));
        }
        // The lock that `evidence.append` takes, held early: the restored head is the entry before this one.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(CHAIN_LOCK)
            .execute(&mut *transaction)
            .await?;
        let restored: Option<(i64, String, String)> = sqlx::query_as(
            "SELECT seq, id::text, encode(hash, 'hex') FROM evidence.ledger ORDER BY seq DESC LIMIT 1",
        )
        .fetch_optional(&mut *transaction)
        .await?;
        let restored_head = restored.map(|(seq, id, hash)| Head { hash, id, seq });
        let fact = Fact {
            entry_type: RESTORE_RECORDED,
            subject: format!("checkpoint:{}", lost.statement.made_at),
            payload: json!({
                "reason": reason,
                "lost_checkpoint": {
                    "key": lost.statement.outside_keys().0,
                    "head": lost_head,
                },
                "restored_head": restored_head,
            }),
            payload_digest: None,
            tool_versions: json!({}),
            actor: ACTOR,
        };
        let id = append(&mut transaction, &fact).await?;
        transaction.commit().await?;
        tracing::warn!(%id, lost = lost_head.seq, "a database restore was recorded");
        let snapshot = self
            .snapshot(None)
            .await?
            .ok_or_else(|| Error::Refused("the restored ledger has no head".to_owned()))?;
        self.seal_snapshot(snapshot).await
    }
}
