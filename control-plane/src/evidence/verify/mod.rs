//! Ledger verification: recomputes every entry's hash in the control plane, independently of SQL,
//! then checks the signed checkpoints and the newest one outside the database (`checkpoints.rs`).
//!
//! Hash format (also in `migrations/0004_evidence_ledger.sql`, which `evidence.append` follows):
//! `hash = sha256(prev_hash ‖ field(seq) ‖ field(id) ‖ field(recorded_at) ‖ field(entry_type) ‖
//! field(subject) ‖ field(payload) ‖ field(payload_digest) ‖ field(tool_versions) ‖ field(actor) ‖
//! field(supersedes))`; `field(v)` is the 4-byte big-endian length and the UTF-8 bytes of the
//! PostgreSQL text form of `v`, or `ff ff ff ff` for NULL; `recorded_at` is UTC RFC 3339 with
//! microseconds; the first `prev_hash` is 32 zero bytes.

pub(super) mod checkpoints;

use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, types::Uuid};

use super::{
    Error,
    checkpoint::{CHECKPOINT_SIGNED, Seal, outside},
};

/// Entries read per query; keyset pages keep memory flat on a large ledger.
/// NOTE: `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` assumes 1000.
const PAGE: i64 = 1000;
pub(super) const GENESIS: [u8; 32] = [0; 32];
/// Every column of the hash input in the text form that the SQL append hashes; times as text,
/// because the control plane has no time crate.
const PAGE_QUERY: &str = "SELECT seq, id, to_char(recorded_at AT TIME ZONE 'UTC', \
     'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS recorded_at, entry_type, subject, payload::text AS payload, payload_digest, \
     tool_versions::text AS tool_versions, actor, supersedes, prev_hash, hash \
     FROM evidence.ledger WHERE seq > $1 ORDER BY seq LIMIT $2";
/// Rows that the `seq` pages cannot place: a `seq` held twice (the key is `seq, recorded_at`) or below 1.
const STRAY_QUERY: &str = "SELECT seq, id, copies FROM (SELECT seq, id, count(*) OVER (PARTITION BY seq) \
     AS copies FROM evidence.ledger) AS l WHERE copies > 1 OR seq < 1 ORDER BY seq, id LIMIT 1";

/// One stored entry as the verification reads it.
#[derive(Debug, sqlx::FromRow)]
pub struct StoredEntry {
    pub seq: i64,
    pub id: Uuid,
    pub recorded_at: String,
    pub entry_type: String,
    pub subject: String,
    pub payload: Option<String>,
    pub payload_digest: Option<String>,
    pub tool_versions: String,
    pub actor: String,
    pub supersedes: Option<Uuid>,
    pub prev_hash: Vec<u8>,
    pub hash: Vec<u8>,
}

/// The first entry that does not verify, and why.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken {
    pub id: Uuid,
    pub seq: i64,
    pub reason: String,
}

/// The verification result: how many entries the ledger holds, the first broken one, the latest
/// checkpoint that verified and the entries after it.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub entries: i64,
    pub first_broken: Option<Broken>,
    pub latest: Option<Latest>,
    pub uncovered: i64,
}

/// A checkpoint entry that verified: its position, the head it names and when it was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub id: Uuid,
    pub seq: i64,
    pub head_seq: i64,
    pub made_at: String,
}

/// The hash that an entry with `prev_hash` must have.
pub fn entry_hash(entry: &StoredEntry, prev_hash: &[u8]) -> [u8; 32] {
    let (seq, id) = (entry.seq.to_string(), entry.id.to_string());
    let supersedes = entry.supersedes.map(|id| id.to_string());
    let fields = [
        Some(seq.as_str()),
        Some(id.as_str()),
        Some(entry.recorded_at.as_str()),
        Some(entry.entry_type.as_str()),
        Some(entry.subject.as_str()),
        entry.payload.as_deref(),
        entry.payload_digest.as_deref(),
        Some(entry.tool_versions.as_str()),
        Some(entry.actor.as_str()),
        supersedes.as_deref(),
    ];
    let mut hasher = Sha256::new();
    hasher.update(prev_hash);
    for field in fields {
        match field {
            // NOTE: a field longer than u32::MAX bytes cannot come from PostgreSQL (1 GB limit).
            Some(text) => {
                let length = u32::try_from(text.len()).unwrap_or(u32::MAX);
                hasher.update(length.to_be_bytes());
                hasher.update(text.as_bytes());
            }
            None => hasher.update([0xff; 4]),
        }
    }
    hasher.finalize().into()
}

/// Checks one entry against the chain so far: its `seq`, its `prev_hash` and its own hash.
pub(super) fn check(entry: &StoredEntry, previous: Option<(i64, &[u8])>) -> Option<String> {
    let (expected_seq, expected_prev) =
        previous.map_or((1, &GENESIS[..]), |(seq, hash)| (seq + 1, hash));
    if entry.seq != expected_seq {
        return Some(format!(
            "seq {} where {expected_seq} was expected: an entry is missing",
            entry.seq
        ));
    }
    if entry.prev_hash != expected_prev {
        return Some("prev_hash is not the hash of the entry before it".to_owned());
    }
    if entry.hash[..] != entry_hash(entry, &entry.prev_hash)[..] {
        return Some("hash does not match the entry's content".to_owned());
    }
    None
}

/// Recomputes the chain after `previous` (`seq` and hash; None: from the first entry) to the head
/// and gives the first entry that does not verify; `each` sees every entry that verified.
pub(super) async fn chain_from(
    transaction: &mut PgConnection,
    mut previous: Option<(i64, Vec<u8>)>,
    mut each: impl FnMut(&StoredEntry),
) -> Result<Option<Broken>, sqlx::Error> {
    let mut after = previous.as_ref().map_or(0, |(seq, _)| *seq);
    loop {
        let page: Vec<StoredEntry> = sqlx::query_as(PAGE_QUERY)
            .bind(after)
            .bind(PAGE)
            .fetch_all(&mut *transaction)
            .await?;
        let Some(last) = page.last() else {
            return Ok(None);
        };
        after = last.seq;
        for entry in &page {
            let chain = previous.as_ref().map(|(seq, hash)| (*seq, hash.as_slice()));
            if let Some(reason) = check(entry, chain) {
                return Ok(Some(Broken {
                    id: entry.id,
                    seq: entry.seq,
                    reason,
                }));
            }
            each(entry);
            previous = Some((entry.seq, entry.hash.clone()));
        }
    }
}

/// Recomputes the whole chain in one snapshot, checks every checkpoint entry and the newest
/// checkpoint outside the database, and reports the problem with the lowest `seq`.
/// ponytail: reads every entry, then more scans for stray rows and the counts (DW-76); after
/// the archive of Story 9.7 the chain needs an anchor (DW-72).
pub async fn verify(pool: &PgPool, seal: &Seal) -> Result<Report, Error> {
    // Outside first: each checkpoint there was appended before it was written, so the snapshot holds it.
    let outside = outside::read(&seal.store).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let mut sealed_entries = Vec::new();
    let chain_broken = chain_from(&mut transaction, None, |entry| {
        if entry.entry_type == CHECKPOINT_SIGNED {
            sealed_entries.push((entry.seq, entry.id, entry.payload.clone()));
        }
    })
    .await?;
    let stray: Option<(i64, Uuid, i64)> = sqlx::query_as(STRAY_QUERY)
        .fetch_optional(&mut *transaction)
        .await?;
    let stray = stray.map(|(seq, id, copies)| {
        let reason = if copies > 1 {
            format!("seq {seq} is held by {copies} entries")
        } else {
            format!("seq {seq} is outside the chain, which starts at 1")
        };
        Broken { id, seq, reason }
    });
    let checked = checkpoints::check_entries(&mut transaction, seal, &sealed_entries).await?;
    let outside_broken = match &outside.newest {
        None => None,
        Some(newest) => {
            checkpoints::check_outside(&mut transaction, seal, newest, &sealed_entries).await?
        }
    };
    // NOTE: entries between a checkpoint's head and its own entry are not covered (a replay moves the entry).
    let (head_seq, latest_seq) = checked
        .latest
        .as_ref()
        .map_or((0, 0), |latest| (latest.head_seq, latest.seq));
    let (entries, uncovered): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE seq > $1 AND seq <> $2) FROM evidence.ledger",
    )
    .bind(head_seq)
    .bind(latest_seq)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    // `min_by_key` keeps the first minimum: a duplicate `seq` reports Story 2.1's reason.
    let first_broken = [stray, chain_broken, checked.broken, outside_broken]
        .into_iter()
        .flatten()
        .min_by_key(|broken| broken.seq);
    Ok(Report {
        entries,
        first_broken,
        latest: checked.latest,
        uncovered,
    })
}

#[cfg(test)]
mod tests;
