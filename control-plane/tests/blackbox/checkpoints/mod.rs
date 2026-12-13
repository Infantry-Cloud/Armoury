//! Story 4.11 helpers: `armoury ledger` runs, the checkpoints in the ledger and outside the
//! database, and the verification and health reports; `signer` has a control plane with a signing
//! key, `key` the keys and cosign, `statement` the signed statement and a superuser's chain changes.

pub mod key;
pub mod signer;
pub mod statement;

use std::time::{Duration, Instant};

use serde_json::Value;
use sqlx::{PgConnection, query_as, query_scalar, types::Uuid};

use super::{
    Finished, Server, Settings, TestResult, database::Store, run_to_exit, s3_stub::S3Stub,
};
use key::Env;

pub const VERIFICATION: &str = "/api/v1/evidence/verification";
pub const HEALTH: &str = "/api/v1/health";
pub const CHECKPOINT_SIGNED: &str = "ledger.checkpoint_signed";
pub const KEY_ADDED: &str = "signing.public_key_added";
pub const RESTORE_RECORDED: &str = "ledger.restore_recorded";
/// Where the signed checkpoints are kept outside the database.
pub const OUTSIDE: &str = "ledger/checkpoints/";
pub const INTERVAL: &str = "ARMOURY_LEDGER_CHECKPOINT_INTERVAL";
/// The verification reasons of architecture.md (Retention, item 2) that the tests name.
pub const UNTRUSTED_KEY: &str = "the checkpoint is not signed by a trusted key";
pub const MALFORMED: &str = "the checkpoint is malformed";
pub const CHAIN_DIFFERS: &str = "the chain does not match the signed checkpoint";
pub const ENDS_BEFORE: &str =
    "the ledger ends before the newest checkpoint kept outside the database";
pub const DIFFERS_OUTSIDE: &str =
    "the ledger differs from the newest checkpoint kept outside the database";
pub const OUTSIDE_UNVERIFIED: &str =
    "the newest checkpoint kept outside the database does not verify";
/// How the one reason line of a refused `armoury ledger` run starts.
const REASON: &str = "armoury ledger: ";
/// How long a checkpoint may take to show (the key import, a signature, two writes); not an assertion.
pub const SEALS_WITHIN: Duration = Duration::from_secs(90);
const RUN_LIMIT: Duration = Duration::from_secs(180);

/// One `ledger.checkpoint_signed` entry: the signed statement and its Sigstore bundle, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub seq: i64,
    pub id: Uuid,
    pub statement: String,
    pub signature: String,
}

impl Sealed {
    pub fn parsed(&self) -> TestResult<statement::Statement> {
        statement::parse(&self.statement)
    }

    /// The keys of the statement object and of the signature object outside the database.
    pub fn outside_keys(&self) -> TestResult<(String, String)> {
        let statement = format!("{OUTSIDE}{}.json", self.parsed()?.made_at);
        Ok((statement.clone(), format!("{statement}.sigstore.json")))
    }

    /// The two objects that the object store must hold for this checkpoint, in key order.
    pub fn outside_objects(&self) -> TestResult<[(String, Vec<u8>); 2]> {
        let (statement, signature) = self.outside_keys()?;
        Ok([
            (statement, self.statement.clone().into_bytes()),
            (signature, self.signature.clone().into_bytes()),
        ])
    }
}

/// Every checkpoint entry in chain order; an error when one has no statement or no signature.
pub async fn checkpoints(sql: &mut PgConnection) -> TestResult<Vec<Sealed>> {
    let rows: Vec<(i64, Uuid, Option<String>, Option<String>)> = query_as(
        "SELECT seq, id, payload->>'statement', payload->>'signature' FROM evidence.ledger \
         WHERE entry_type = $1 ORDER BY seq",
    )
    .bind(CHECKPOINT_SIGNED)
    .fetch_all(sql)
    .await?;
    let mut sealed = Vec::new();
    for (seq, id, statement, signature) in rows {
        let text = |value: Option<String>| value.filter(|text| !text.is_empty());
        let (Some(statement), Some(signature)) = (text(statement), text(signature)) else {
            return Err(format!("the checkpoint entry {seq} is not signed").into());
        };
        sealed.push(Sealed {
            seq,
            id,
            statement,
            signature,
        });
    }
    Ok(sealed)
}

/// How many entries of `entry_type` the ledger holds.
pub async fn entries_of(sql: &mut PgConnection, entry_type: &str) -> TestResult<i64> {
    let count = query_scalar("SELECT count(*) FROM evidence.ledger WHERE entry_type = $1")
        .bind(entry_type)
        .fetch_one(sql)
        .await?;
    Ok(count)
}

/// The objects under `ledger/checkpoints/` as (key, bytes), ordered by key.
pub fn outside(store: &S3Stub) -> Vec<(String, Vec<u8>)> {
    let mut objects = store.objects();
    objects.retain(|(key, _)| key.starts_with(OUTSIDE));
    objects
}

/// Waits until the ledger of `store` holds `count` checkpoints and its object store holds both
/// objects of each; an error with the log of `server` after `SEALS_WITHIN`.
pub async fn wait_sealed(store: &Store, server: &Server, count: usize) -> TestResult<Vec<Sealed>> {
    let mut sql = store.sql().await?;
    let started = Instant::now();
    loop {
        let entries = checkpoints(&mut sql).await?;
        let objects = outside(&store.object_store).len();
        if entries.len() >= count && objects >= 2 * count {
            return Ok(entries);
        }
        if started.elapsed() > SEALS_WITHIN {
            return Err(format!(
                "{} checkpoint entries and {objects} outside objects after {SEALS_WITHIN:?}, \
                 where {count} checkpoints were expected:\n{}",
                entries.len(),
                server.log()
            )
            .into());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Waits for what every control plane appends at its start (its signing key entry and the first
/// checkpoint, both outside too) and gives the number of ledger entries then; Story 2.1 counts after it.
pub async fn started(store: &Store, server: &Server) -> TestResult<i64> {
    wait_sealed(store, server, 1).await?;
    let mut sql = store.sql().await?;
    Ok(query_scalar("SELECT count(*) FROM evidence.ledger")
        .fetch_one(&mut sql)
        .await?)
}

/// The verification report of an answer with status 200.
pub fn verification(server: &Server, cookie: &str) -> TestResult<Value> {
    let response = server.with_session("GET", VERIFICATION, cookie)?;
    assert_eq!(response.status, 200, "{}", response.body);
    response.json()
}

/// The message of the health warning with the code `checkpoint`, when the report has one.
pub fn checkpoint_warning(server: &Server, cookie: &str) -> TestResult<Option<String>> {
    let response = server.with_session("GET", HEALTH, cookie)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let report = response.json()?;
    let warnings = report["warnings"]
        .as_array()
        .ok_or_else(|| format!("`warnings` is a list: {report}"))?;
    Ok(warnings
        .iter()
        .find(|warning| warning["code"] == "checkpoint")
        .map(|warning| warning["message"].as_str().unwrap_or_default().to_owned()))
}

impl Settings {
    /// Runs `armoury ledger <args>` to its exit, with `env` on top of the database and object
    /// store settings of the control plane.
    pub fn ledger(&self, env: &Env, args: &[&str]) -> TestResult<Finished> {
        let mut command = self.command();
        command.arg("ledger").args(args);
        for (name, value) in env {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        run_to_exit(command, "ledger", RUN_LIMIT)
    }
}

impl Finished {
    /// The reason lines of an `armoury ledger` run, without their `armoury ledger: ` start.
    pub fn ledger_reasons(&self) -> Vec<&str> {
        self.output
            .lines()
            .filter_map(|line| line.strip_prefix(REASON))
            .collect()
    }

    /// True when the run refused by itself (exit 1, not a panic) with one reason line that holds
    /// every part.
    pub fn refused_with(&self, parts: &[&str]) -> bool {
        let one = matches!(self.ledger_reasons().as_slice(), [reason] if parts.iter().all(|part| reason.contains(part)));
        self.code == Some(1) && one
    }
}
