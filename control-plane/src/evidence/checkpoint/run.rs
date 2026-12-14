//! One run of the checkpoint job: verify the newest outside checkpoint, write a missing one from
//! the ledger, check continuity, then sign the head of one snapshot, append it and write it outside.

use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    ACTOR, CHAIN_LOCK, CHECKPOINT_SIGNED, Checkpoints, DIFFERS_OUTSIDE, ENDS_BEFORE, MALFORMED,
    OUTSIDE_UNVERIFIED,
    outside::{self, Outside},
    statement::{Head, Sealed, Statement, Verified, verify_sealed},
};
use crate::evidence::{
    Error, Fact, append,
    verify::{chain_from, checkpoints::stored_at},
};

/// An entry time and the checkpoint time as the hash format writes them.
const HEAD_QUERY: &str = "SELECT seq, id::text, encode(hash, 'hex'), entry_type, payload::text, \
     to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), \
     (SELECT to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') \
        FROM evidence.ledger ORDER BY seq LIMIT 1), \
     to_char(clock_timestamp() AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') \
     FROM evidence.ledger ORDER BY seq DESC LIMIT 1";

/// What a run did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A new checkpoint entry (`id`) of the head `head_seq`.
    Sealed { id: Uuid, head_seq: i64 },
    /// The head is a checkpoint entry with no unsealed entry before it: nothing new to seal.
    Idle,
}

/// The head of one snapshot and the times of its statement.
pub(super) struct Snapshot {
    head: Head,
    from: String,
    to: String,
    made_at: String,
}

impl Checkpoints {
    /// One run of the job (architecture.md, Retention item 2, "Continuity").
    pub async fn run(&self) -> Result<Outcome, Error> {
        self.ensure_key_entry().await?;
        let outside = outside::read(&self.seal.store).await?;
        let mut newest = self.verified_newest(&outside).await?;
        if let Some(written) = self.write_missing(&outside.keys).await?
            && newest
                .as_ref()
                .is_none_or(|known| known.statement.made_at < written.statement.made_at)
        {
            newest = Some(written);
        }
        let outside_head = newest.map(|verified| verified.statement.head);
        match self.snapshot(Some(outside_head)).await? {
            Some(snapshot) => self.seal_snapshot(snapshot).await,
            None => Ok(Outcome::Idle),
        }
    }

    /// The newest outside checkpoint, verified; Err when it does not verify.
    pub(super) async fn verified_newest(
        &self,
        outside: &Outside,
    ) -> Result<Option<Verified>, Error> {
        let Some(newest) = &outside.newest else {
            return Ok(None);
        };
        match newest.verify(&self.seal).await? {
            Some(verified) => Ok(Some(verified)),
            None => Err(Error::Refused(format!(
                "{OUTSIDE_UNVERIFIED}: {}",
                newest.key
            ))),
        }
    }

    /// Writes the latest checkpoint entry outside when it is missing there; gives it when written.
    async fn write_missing(&self, keys: &[String]) -> Result<Option<Verified>, Error> {
        let latest: Option<(i64, Option<String>)> = sqlx::query_as(
            "SELECT seq, payload::text FROM evidence.ledger WHERE entry_type = $1 ORDER BY seq DESC LIMIT 1",
        )
        .bind(CHECKPOINT_SIGNED)
        .fetch_optional(&self.pool)
        .await?;
        let Some((seq, payload)) = latest else {
            return Ok(None);
        };
        let sealed = Sealed::parse(payload.as_deref());
        let statement = sealed
            .as_ref()
            .and_then(|sealed| Statement::parse(&sealed.statement));
        if statement.is_some_and(|statement| outside::holds(keys, &statement)) {
            return Ok(None);
        }
        let verified = verify_sealed(&self.seal, sealed)
            .await?
            .map_err(|problem| Error::Refused(format!("the checkpoint entry {seq}: {problem}")))?;
        outside::write(
            &self.seal.store,
            &verified.statement.made_at,
            &verified.sealed,
        )
        .await?;
        tracing::info!(
            seq,
            "a checkpoint was written outside the database from the ledger"
        );
        Ok(Some(verified))
    }

    /// The head of one snapshot. `continuity`: Some(outside head) checks that the ledger holds it
    /// and verifies on to the head, and gives None for an idle ledger; None (a restore) checks nothing.
    pub(super) async fn snapshot(
        &self,
        continuity: Option<Option<Head>>,
    ) -> Result<Option<Snapshot>, Error> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await?;
        let (seq, id, hash, entry_type, payload, to, from, made_at): (
            i64,
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            String,
        ) = sqlx::query_as(HEAD_QUERY)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or_else(|| Error::Refused("the ledger is empty".to_owned()))?;
        if let Some(outside_head) = continuity {
            continuous(&mut transaction, outside_head.as_ref()).await?;
            if entry_type == CHECKPOINT_SIGNED && !self.leaves_unsealed(seq, payload).await? {
                return Ok(None);
            }
        }
        transaction.commit().await?;
        Ok(Some(Snapshot {
            head: Head { hash, id, seq },
            from,
            to,
            made_at,
        }))
    }

    /// True when the head checkpoint at `seq` is a trusted one and entries stand between it and the
    /// head it names: no checkpoint covers them. A head checkpoint that does not verify seals nothing.
    async fn leaves_unsealed(&self, seq: i64, payload: Option<String>) -> Result<bool, Error> {
        let verified = verify_sealed(&self.seal, Sealed::parse(payload.as_deref())).await?;
        Ok(verified.is_ok_and(|verified| verified.statement.head.seq < seq - 1))
    }

    /// Signs the statement of `snapshot`, appends it, then writes it outside the database.
    pub(super) async fn seal_snapshot(&self, snapshot: Snapshot) -> Result<Outcome, Error> {
        let fingerprint = self.key.public().fingerprint.clone();
        let head_seq = snapshot.head.seq;
        let statement = Statement::new(
            snapshot.head,
            snapshot.from,
            snapshot.to,
            snapshot.made_at,
            fingerprint,
        );
        let text = statement.text()?;
        let signature = self.key.sign(&self.seal.cosign, text.as_bytes()).await?;
        let sealed = Sealed {
            statement: text,
            signature,
        };
        if Statement::parse(&sealed.statement).is_none() {
            return Err(Error::Refused(format!("the new statement: {MALFORMED}")));
        }
        // The ledger is append-only: a signature that verification refuses would break it for good.
        verify_sealed(&self.seal, Some(sealed.clone()))
            .await?
            .map_err(|problem| Error::Refused(format!("the new checkpoint: {problem}")))?;
        let mut transaction = self.pool.begin().await?;
        // Another run (the Pod's loop or `armoury ledger checkpoint`) may have sealed this head meanwhile.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(CHAIN_LOCK)
            .execute(&mut *transaction)
            .await?;
        let sealed_meanwhile: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM evidence.ledger WHERE seq > $1 AND entry_type = $2)",
        )
        .bind(head_seq)
        .bind(CHECKPOINT_SIGNED)
        .fetch_one(&mut *transaction)
        .await?;
        if sealed_meanwhile {
            return Ok(Outcome::Idle);
        }
        let fact = Fact {
            entry_type: CHECKPOINT_SIGNED,
            subject: format!("checkpoint:{}", statement.made_at),
            payload: sealed.payload(),
            payload_digest: None,
            tool_versions: serde_json::json!({}),
            actor: ACTOR,
        };
        let id = append(&mut transaction, &fact).await?;
        transaction.commit().await?;
        tracing::info!(%id, head_seq, made_at = statement.made_at, "ledger checkpoint signed");
        outside::write(&self.seal.store, &statement.made_at, &sealed).await?;
        Ok(Outcome::Sealed { id, head_seq })
    }
}

/// The ledger holds `outside_head` and the chain verifies from it (from the start without one).
async fn continuous(
    transaction: &mut PgConnection,
    outside_head: Option<&Head>,
) -> Result<(), Error> {
    let previous = match outside_head {
        None => None,
        Some(head) => {
            let stored = stored_at(transaction, head.seq).await?;
            let where_head = || format!("(its head is entry {} with id {})", head.seq, head.id);
            match stored {
                None => return Err(Error::Refused(format!("{ENDS_BEFORE} {}", where_head()))),
                Some((id, hash)) if id == head.id && hash == head.hash => {
                    let bytes =
                        hex::decode(&hash).map_err(|error| Error::Refused(error.to_string()))?;
                    Some((head.seq, bytes))
                }
                Some(_) => {
                    return Err(Error::Refused(format!(
                        "{DIFFERS_OUTSIDE} {}",
                        where_head()
                    )));
                }
            }
        }
    };
    match chain_from(transaction, previous, |_| {}).await? {
        None => Ok(()),
        Some(broken) => Err(Error::Refused(format!(
            "the chain does not verify at entry {} ({}): {}",
            broken.seq, broken.id, broken.reason
        ))),
    }
}
