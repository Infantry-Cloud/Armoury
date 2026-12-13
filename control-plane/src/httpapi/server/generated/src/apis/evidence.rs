use async_trait::async_trait;
use axum::extract::*;
use axum_extra::extract::CookieJar;
use bytes::Bytes;
use headers::Host;
use http::Method;
use serde::{Deserialize, Serialize};

use crate::{models, types::*};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetEvidenceVerificationResponse {
    /// The result of the recomputation.
    Status200_TheResultOfTheRecomputation
    (models::EvidenceVerification)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Evidence
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Evidence<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Recompute the ledger's hash chain, check its signed checkpoints, and report it intact or its first broken entry.
    ///
    /// GetEvidenceVerification - GET /api/v1/evidence/verification
    async fn get_evidence_verification(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetEvidenceVerificationResponse, E>;
}
