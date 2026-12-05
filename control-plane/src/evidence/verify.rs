//! Ledger verification: recomputes every entry's hash in the control plane, independently of SQL.
//!
//! Hash format (also in `migrations/0004_evidence_ledger.sql`, which `evidence.append` follows):
//! `hash = sha256(prev_hash ‖ field(seq) ‖ field(id) ‖ field(recorded_at) ‖ field(entry_type) ‖
//! field(subject) ‖ field(payload) ‖ field(payload_digest) ‖ field(tool_versions) ‖ field(actor) ‖
//! field(supersedes))`; `field(v)` is the 4-byte big-endian length and the UTF-8 bytes of the
//! PostgreSQL text form of `v`, or `ff ff ff ff` for NULL; `recorded_at` is UTC RFC 3339 with
//! microseconds; the first `prev_hash` is 32 zero bytes.

use sha2::{Digest, Sha256};
use sqlx::{PgPool, types::Uuid};

/// Entries read per query; keyset pages keep memory flat on a large ledger.
/// NOTE: `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` assumes 1000.
const PAGE: i64 = 1000;
const GENESIS: [u8; 32] = [0; 32];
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

/// The verification result: how many entries the ledger holds and the first broken one.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub entries: i64,
    pub first_broken: Option<Broken>,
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
fn check(entry: &StoredEntry, previous: Option<(i64, &[u8])>) -> Option<String> {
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

/// Recomputes the whole chain in one snapshot and reports the first entry that does not verify.
/// ponytail: reads every entry, then two more scans for stray rows and the count (DW-76); after
/// the archive of Story 9.7 the chain needs an anchor (DW-72).
pub async fn verify(pool: &PgPool) -> Result<Report, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let mut previous: Option<(i64, Vec<u8>)> = None;
    let mut report = Report {
        entries: 0,
        first_broken: None,
    };
    let mut after = 0_i64;
    'pages: loop {
        let page: Vec<StoredEntry> = sqlx::query_as(PAGE_QUERY)
            .bind(after)
            .bind(PAGE)
            .fetch_all(&mut *transaction)
            .await?;
        let Some(last) = page.last() else { break };
        after = last.seq;
        for entry in &page {
            let chain = previous.as_ref().map(|(seq, hash)| (*seq, hash.as_slice()));
            if let Some(reason) = check(entry, chain) {
                report.first_broken = Some(Broken {
                    id: entry.id,
                    seq: entry.seq,
                    reason,
                });
                break 'pages;
            }
            previous = Some((entry.seq, entry.hash.clone()));
        }
    }
    let stray: Option<(i64, Uuid, i64)> = sqlx::query_as(STRAY_QUERY)
        .fetch_optional(&mut *transaction)
        .await?;
    if let Some((seq, id, copies)) = stray
        && report
            .first_broken
            .as_ref()
            .is_none_or(|broken| seq <= broken.seq)
    {
        let reason = if copies > 1 {
            format!("seq {seq} is held by {copies} entries")
        } else {
            format!("seq {seq} is outside the chain, which starts at 1")
        };
        report.first_broken = Some(Broken { id, seq, reason });
    }
    report.entries = sqlx::query_scalar("SELECT count(*) FROM evidence.ledger")
        .fetch_one(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(seq: i64, prev_hash: Vec<u8>) -> StoredEntry {
        let mut entry = StoredEntry {
            seq,
            id: Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001),
            recorded_at: "2026-12-04T21:28:54.123456Z".to_owned(),
            entry_type: "triage.decision".to_owned(),
            subject: "finding:größe".to_owned(),
            payload: Some(r#"{"decision": "not_affected"}"#.to_owned()),
            payload_digest: None,
            tool_versions: "{}".to_owned(),
            actor: "user:analyst".to_owned(),
            supersedes: None,
            prev_hash,
            hash: Vec::new(),
        };
        entry.hash = entry_hash(&entry, &entry.prev_hash).to_vec();
        entry
    }

    /// NOTE: a deployed ledger holds this format; `evidence.hash_field` in SQL gives the same value.
    #[test]
    fn the_hash_format_has_a_known_answer() {
        let first = entry(1, GENESIS.to_vec());
        assert_eq!(
            hex::encode(&first.hash),
            "1bc9b19a0881e7d186c78c3883edf71144356512e9445c20612e42f1a4e26526"
        );
    }

    #[test]
    fn a_null_field_differs_from_an_empty_one_and_every_field_counts() {
        let first = entry(1, GENESIS.to_vec());
        assert_eq!(check(&first, None), None);
        let mut empty = entry(1, GENESIS.to_vec());
        empty.payload_digest = Some(String::new());
        assert_ne!(entry_hash(&empty, &GENESIS), entry_hash(&first, &GENESIS));
        // Moving bytes between two fields changes the hash: the lengths separate them.
        let mut shifted = entry(1, GENESIS.to_vec());
        shifted.entry_type = "triage.decisionfinding:".to_owned();
        shifted.subject = "größe".to_owned();
        assert_ne!(entry_hash(&shifted, &GENESIS), entry_hash(&first, &GENESIS));
    }

    #[test]
    fn reports_a_gap_a_wrong_link_and_changed_content() {
        let first = entry(1, GENESIS.to_vec());
        let second = entry(2, first.hash.clone());
        assert_eq!(check(&second, Some((1, &first.hash))), None);
        let gap = entry(3, first.hash.clone());
        assert!(
            check(&gap, Some((1, &first.hash))).is_some_and(|reason| reason.contains("missing"))
        );
        assert!(
            check(&second, Some((1, &GENESIS))).is_some_and(|reason| reason.contains("prev_hash"))
        );
        let mut changed = entry(2, first.hash.clone());
        changed.actor = "user:mallory".to_owned();
        assert!(
            check(&changed, Some((1, &first.hash)))
                .is_some_and(|reason| reason.contains("content"))
        );
    }
}
