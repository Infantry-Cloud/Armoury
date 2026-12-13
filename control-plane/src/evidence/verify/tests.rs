//! The hash format and the checks of one entry against the chain.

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
    assert!(check(&gap, Some((1, &first.hash))).is_some_and(|reason| reason.contains("missing")));
    assert!(check(&second, Some((1, &GENESIS))).is_some_and(|reason| reason.contains("prev_hash")));
    let mut changed = entry(2, first.hash.clone());
    changed.actor = "user:mallory".to_owned();
    assert!(
        check(&changed, Some((1, &first.hash))).is_some_and(|reason| reason.contains("content"))
    );
}
