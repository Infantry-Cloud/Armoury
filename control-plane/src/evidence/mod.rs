//! Evidence capability: the hash-chained ledger that `evidence.append` writes, and its verification.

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
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::{auth::Claims, httpapi::Api};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading the ledger failed: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the verification queue is closed")]
    Closed,
}

/// The ledger as the application login reads it; `main.rs` builds it with the shared pool.
/// NOTE: no Rust write path yet; Story 2.2 is the first caller of `evidence.append`.
#[derive(Clone, Debug)]
pub struct Ledger {
    pool: PgPool,
    /// One verification at a time: each holds a pooled connection for the whole scan.
    verifying: Arc<Semaphore>,
}

impl Ledger {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            verifying: Arc::new(Semaphore::new(1)),
        }
    }

    /// Recomputes the chain and gives the contract's report.
    pub async fn verification(&self) -> Result<models::EvidenceVerification, Error> {
        let _permit = self.verifying.acquire().await.map_err(|_| Error::Closed)?;
        let report = verify::verify(&self.pool).await?;
        let status = if report.first_broken.is_some() {
            "broken"
        } else {
            "intact"
        };
        let mut body = models::EvidenceVerification::new(status.to_owned(), report.entries);
        body.first_broken = report.first_broken.map(|broken| {
            models::BrokenEntry::new(broken.id.to_string(), broken.seq, broken.reason)
        });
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
