//! The signed checkpoint statement (architecture.md, Retention item 2): one compact JSON object,
//! its ledger payload and its keys outside the database, each read strictly.

use serde::{Deserialize, Serialize};

use super::{CHAIN_DIFFERS, MALFORMED, Seal, UNTRUSTED_KEY};
use crate::evidence::Error;

pub const FORMAT: &str = "armoury-ledger-checkpoint";
const VERSION: u32 = 1;
/// Where the checkpoints are kept outside the database, beside the content objects.
pub const OUTSIDE: &str = "ledger/checkpoints/";
/// An entry time as the hash format writes it: UTC with microseconds, 27 characters.
const TIME_LENGTH: usize = "2026-12-13T10:11:12.123456Z".len();

/// The signed bytes; fields in key order, so the serialised form is the canonical one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub entries: i64,
    pub format: String,
    pub from: String,
    pub head: Head,
    pub key_fingerprint: String,
    pub made_at: String,
    pub to: String,
    pub version: u32,
}

/// One ledger entry as a checkpoint names it: `seq`, `id` and the hash in hex.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub hash: String,
    pub id: String,
    pub seq: i64,
}

/// The payload of `ledger.checkpoint_signed`: the statement and its Sigstore bundle as exact strings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    pub statement: String,
    pub signature: String,
}

impl Statement {
    /// The statement of a head; `from` and `to` are the first and the head entry times.
    pub fn new(
        head: Head,
        from: String,
        to: String,
        made_at: String,
        key_fingerprint: String,
    ) -> Self {
        Self {
            entries: head.seq,
            format: FORMAT.to_owned(),
            from,
            head,
            key_fingerprint,
            made_at,
            to,
            version: VERSION,
        }
    }

    /// The compact JSON text that is signed.
    pub fn text(&self) -> Result<String, Error> {
        serde_json::to_string(self).map_err(|error| Error::Refused(error.to_string()))
    }

    /// Reads `text`; None unless it is exactly the canonical text of a version 1 statement.
    pub fn parse(text: &str) -> Option<Self> {
        let statement: Self = serde_json::from_str(text).ok()?;
        let time = |value: &str| value.len() == TIME_LENGTH && value.ends_with('Z');
        let hex = |value: &str| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        };
        let valid = statement.format == FORMAT
            && statement.version == VERSION
            && statement.head.seq >= 1
            && statement.entries == statement.head.seq
            && hex(&statement.head.hash)
            && uuid::Uuid::parse_str(&statement.head.id)
                .is_ok_and(|id| id.to_string() == statement.head.id)
            && [&statement.from, &statement.to, &statement.made_at]
                .iter()
                .all(|value| time(value));
        (valid && statement.text().ok().as_deref() == Some(text)).then_some(statement)
    }

    /// The keys of the statement object and of its signature object outside the database.
    pub fn outside_keys(&self) -> (String, String) {
        outside_keys(&self.made_at)
    }
}

pub fn outside_keys(made_at: &str) -> (String, String) {
    let statement = format!("{OUTSIDE}{made_at}.json");
    let signature = format!("{statement}.sigstore.json");
    (statement, signature)
}

impl Sealed {
    /// Reads the payload text of a checkpoint entry; None unless it has exactly the two strings.
    pub fn parse(payload: Option<&str>) -> Option<Self> {
        serde_json::from_str(payload?).ok()
    }

    pub fn payload(&self) -> serde_json::Value {
        serde_json::json!({ "statement": self.statement, "signature": self.signature })
    }
}

/// A checkpoint that verified: its statement and the exact bytes.
#[derive(Clone, Debug)]
pub struct Verified {
    pub statement: Statement,
    pub sealed: Sealed,
}

/// Why a checkpoint does not hold, as the verification report says it.
pub type Problem = &'static str;

/// Parses `sealed` and checks its signature with a trusted key; Err only when cosign cannot run.
pub async fn verify_sealed(
    seal: &Seal,
    sealed: Option<Sealed>,
) -> Result<Result<Verified, Problem>, Error> {
    let Some(sealed) = sealed else {
        return Ok(Err(MALFORMED));
    };
    let Some(statement) = Statement::parse(&sealed.statement) else {
        return Ok(Err(MALFORMED));
    };
    let trusted = seal
        .trust
        .verifies(
            &seal.cosign,
            &statement.key_fingerprint,
            sealed.statement.as_bytes(),
            sealed.signature.as_bytes(),
        )
        .await?;
    if !trusted {
        return Ok(Err(UNTRUSTED_KEY));
    }
    Ok(Ok(Verified { statement, sealed }))
}

/// True when the stored entry at the head's `seq` has the head's `id` and hash.
pub fn matches(head: &Head, stored: Option<&(String, String)>) -> Result<(), Problem> {
    match stored {
        Some((id, hash)) if *id == head.id && *hash == head.hash => Ok(()),
        _ => Err(CHAIN_DIFFERS),
    }
}
