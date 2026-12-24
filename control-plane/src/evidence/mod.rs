//! Evidence capability: the hash-chained ledger that `evidence.append` writes, its signed
//! checkpoints and its verification.

pub mod checkpoint;
mod verify;

use std::sync::Arc;

use armoury_httpapi::{
    apis::evidence::{Evidence, GetEvidenceVerificationResponse},
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use sqlx::{PgConnection, PgPool};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{auth::Claims, blob, httpapi::Api, signing};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading the ledger failed: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the verification queue is closed")]
    Closed,
    #[error("signing: {0}")]
    Signing(#[from] signing::Error),
    #[error("the checkpoints outside the database: {0}")]
    Store(#[from] blob::Error),
    #[error("{0}")]
    Refused(String),
    #[error("the checkpoints outside the database: {0}")]
    Outside(String),
}

/// One fact for the ledger: it holds its full content, never a credential.
pub struct Fact<'a> {
    pub entry_type: &'a str,
    pub subject: String,
    pub payload: serde_json::Value,
    /// `sha256:<hex>` of content stored outside the ledger (an SBOM), else None.
    pub payload_digest: Option<String>,
    /// The tool versions that made the fact, for example `{"syft": "1.57.2"}`; `{}` for none.
    pub tool_versions: serde_json::Value,
    pub actor: &'a str,
}

/// Appends `fact` in the caller's READ COMMITTED transaction, so it commits with the data it records.
pub async fn append(transaction: &mut PgConnection, fact: &Fact<'_>) -> sqlx::Result<Uuid> {
    append_superseding(transaction, fact, None).await
}

/// `append` for a fact that replaces an earlier one: `supersedes` is the ID of that entry.
pub async fn append_superseding(
    transaction: &mut PgConnection,
    fact: &Fact<'_>,
    supersedes: Option<Uuid>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "SELECT evidence.append(entry_type => $1, subject => $2, payload => $3::jsonb, \
         payload_digest => $4, tool_versions => $5::jsonb, actor => $6, supersedes => $7)",
    )
    .bind(fact.entry_type)
    .bind(&fact.subject)
    .bind(fact.payload.to_string())
    .bind(&fact.payload_digest)
    .bind(fact.tool_versions.to_string())
    .bind(fact.actor)
    .bind(supersedes)
    .fetch_one(transaction)
    .await
}

/// The advisory lock key of the ledger chain that `evidence.append` takes ('evidence' as ASCII bytes).
pub const CHAIN_LOCK: i64 = 7_311_146_925_001_958_245;

/// Takes the chain lock that `append` takes, until the caller commits: ledger writers wait from here.
pub async fn hold_chain(transaction: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(CHAIN_LOCK)
        .execute(transaction)
        .await
        .map(|_| ())
}

/// Facts held back to the end of a transaction: `append` takes the chain lock until the commit, so
/// the bundle import's bulk writes run first and other ledger writers wait seconds, not minutes.
#[derive(Default)]
pub struct Deferred(Vec<Held>);

struct Held {
    entry_type: String,
    subject: String,
    payload: serde_json::Value,
    payload_digest: Option<String>,
    tool_versions: serde_json::Value,
    actor: String,
}

impl Deferred {
    /// Appends every held fact, in order, in the transaction that wrote their data.
    pub async fn append_all(self, transaction: &mut PgConnection) -> sqlx::Result<()> {
        for held in &self.0 {
            let fact = Fact {
                entry_type: &held.entry_type,
                subject: held.subject.clone(),
                payload: held.payload.clone(),
                payload_digest: held.payload_digest.clone(),
                tool_versions: held.tool_versions.clone(),
                actor: &held.actor,
            };
            append(&mut *transaction, &fact).await?;
        }
        Ok(())
    }
}

/// Appends `fact` now, or holds it in `deferred` for `Deferred::append_all` in the same transaction.
pub async fn append_or_defer(
    transaction: &mut PgConnection,
    fact: Fact<'_>,
    deferred: Option<&mut Deferred>,
) -> sqlx::Result<()> {
    match deferred {
        None => append(transaction, &fact).await.map(|_| ()),
        Some(deferred) => {
            deferred.0.push(Held {
                entry_type: fact.entry_type.to_owned(),
                subject: fact.subject,
                payload: fact.payload,
                payload_digest: fact.payload_digest,
                tool_versions: fact.tool_versions,
                actor: fact.actor.to_owned(),
            });
            Ok(())
        }
    }
}

/// The ledger as the application login reads it; `main.rs` builds it with the shared pool.
#[derive(Clone, Debug)]
pub struct Ledger {
    pool: PgPool,
    /// The trusted keys and the object store that the checkpoint checks read.
    seal: checkpoint::Seal,
    /// One verification at a time: each holds a pooled connection for the whole scan.
    verifying: Arc<Semaphore>,
}

impl Ledger {
    pub fn new(pool: PgPool, seal: checkpoint::Seal) -> Self {
        Self {
            pool,
            seal,
            verifying: Arc::new(Semaphore::new(1)),
        }
    }

    /// Recomputes the chain and gives the contract's report.
    pub async fn verification(&self) -> Result<models::EvidenceVerification, Error> {
        let _permit = self.verifying.acquire().await.map_err(|_| Error::Closed)?;
        let report = verify::verify(&self.pool, &self.seal).await?;
        let status = if report.first_broken.is_some() {
            "broken"
        } else {
            "intact"
        };
        let mut body =
            models::EvidenceVerification::new(status.to_owned(), report.entries, report.uncovered);
        body.first_broken = report.first_broken.map(|broken| {
            models::BrokenEntry::new(broken.id.to_string(), broken.seq, broken.reason)
        });
        body.latest_checkpoint = report
            .latest
            .map(|latest| -> Result<_, Error> {
                let made_at = latest.made_at.parse().map_err(|error| {
                    Error::Refused(format!("the checkpoint time {}: {error}", latest.made_at))
                })?;
                Ok(models::LatestCheckpoint::new(
                    latest.id.to_string(),
                    latest.seq,
                    latest.head_seq,
                    made_at,
                ))
            })
            .transpose()?;
        Ok(body)
    }
}

#[async_trait]
impl Evidence for Api {
    type Claims = Claims;

    async fn get_evidence_verification(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetEvidenceVerificationResponse, ()> {
        match self.ledger.verification().await {
            Ok(body) => {
                if let Some(broken) = &body.first_broken {
                    tracing::warn!(
                        seq = broken.seq,
                        id = broken.id,
                        reason = broken.reason,
                        "the evidence ledger does not verify"
                    );
                }
                Ok(GetEvidenceVerificationResponse::Status200_TheResultOfTheRecomputation(body))
            }
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "verifying the ledger failed");
                Err(())
            }
        }
    }
}
