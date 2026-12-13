//! The checkpoint part of the verification: each checkpoint entry against a trusted key and the
//! chain at its head, then the newest checkpoint outside the database against the ledger.

use sqlx::{PgConnection, types::Uuid};

use super::{Broken, Latest};
use crate::evidence::{
    Error,
    checkpoint::{
        CHAIN_DIFFERS, DIFFERS_OUTSIDE, ENDS_BEFORE, OUTSIDE_UNVERIFIED, Seal,
        outside::Newest,
        statement::{Head, Sealed, matches, verify_sealed},
    },
};

/// The checkpoint entries as the chain scan saw them: `seq`, `id` and the payload text.
pub type SealedEntry = (i64, Uuid, Option<String>);

/// The latest checkpoint entry that verified, and the first that does not.
pub struct Checked {
    pub latest: Option<Latest>,
    pub broken: Option<Broken>,
}

/// Checks each checkpoint entry in chain order and stops at the first that does not hold.
pub async fn check_entries(
    transaction: &mut PgConnection,
    seal: &Seal,
    entries: &[SealedEntry],
) -> Result<Checked, Error> {
    let mut checked = Checked {
        latest: None,
        broken: None,
    };
    for (seq, id, payload) in entries {
        let verified = verify_sealed(seal, Sealed::parse(payload.as_deref())).await?;
        // A head at or below the previous one is a replayed older checkpoint.
        let previous_head = checked.latest.as_ref().map_or(0, |latest| latest.head_seq);
        let result = match verified {
            Ok(verified)
                if verified.statement.head.seq < *seq
                    && verified.statement.head.seq > previous_head =>
            {
                let head = &verified.statement.head;
                let stored = stored_at(transaction, head.seq).await?;
                matches(head, stored.as_ref()).map(|()| verified)
            }
            Ok(_) => Err(CHAIN_DIFFERS),
            Err(problem) => Err(problem),
        };
        match result {
            Ok(verified) => {
                checked.latest = Some(Latest {
                    id: *id,
                    seq: *seq,
                    head_seq: verified.statement.head.seq,
                    made_at: verified.statement.made_at,
                });
            }
            Err(problem) => {
                checked.broken = Some(Broken {
                    id: *id,
                    seq: *seq,
                    reason: problem.to_owned(),
                });
                break;
            }
        }
    }
    Ok(checked)
}

/// The ledger must hold the head of the newest outside checkpoint. A newest object that does not
/// verify is reported at its ledger entry; Err when the ledger has none, so never `intact`.
pub async fn check_outside(
    transaction: &mut PgConnection,
    seal: &Seal,
    newest: &Newest,
    entries: &[SealedEntry],
) -> Result<Option<Broken>, Error> {
    let Some(verified) = newest.verify(seal).await? else {
        let made_at = newest.made_at();
        let ledger_copy = entries.iter().find(|(_, _, payload)| {
            made_at.is_some() && made_at_of(payload.as_deref()).as_deref() == made_at
        });
        return match ledger_copy {
            Some((seq, id, _)) => Ok(Some(Broken {
                id: *id,
                seq: *seq,
                reason: format!("{OUTSIDE_UNVERIFIED}: {}", newest.key),
            })),
            None => Err(Error::Outside(format!(
                "{OUTSIDE_UNVERIFIED}: {}",
                newest.key
            ))),
        };
    };
    let head = verified.statement.head;
    let stored = stored_at(transaction, head.seq).await?;
    let reason = match (&stored, matches(&head, stored.as_ref())) {
        (_, Ok(())) => return Ok(None),
        (None, _) => ENDS_BEFORE,
        (Some(_), _) => DIFFERS_OUTSIDE,
    };
    Ok(Some(named(&head, reason)))
}

/// The problem at the outside head, which names its `seq` and `id`.
fn named(head: &Head, reason: &str) -> Broken {
    Broken {
        id: Uuid::parse_str(&head.id).unwrap_or_default(),
        seq: head.seq,
        reason: format!(
            "{reason} (its head is entry {} with id {})",
            head.seq, head.id
        ),
    }
}

/// The `made_at` of a checkpoint payload, read loosely to find the ledger copy of an object.
fn made_at_of(payload: Option<&str>) -> Option<String> {
    let sealed = Sealed::parse(payload)?;
    let statement: serde_json::Value = serde_json::from_str(&sealed.statement).ok()?;
    statement["made_at"].as_str().map(str::to_owned)
}

/// The `id` and hex hash of the stored entry at `seq`.
pub async fn stored_at(
    transaction: &mut PgConnection,
    seq: i64,
) -> Result<Option<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id::text, encode(hash, 'hex') FROM evidence.ledger WHERE seq = $1 ORDER BY id LIMIT 1",
    )
    .bind(seq)
    .fetch_optional(transaction)
    .await
}
