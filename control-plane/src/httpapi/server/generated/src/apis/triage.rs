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
pub enum RecordDecisionResponse {
    /// The decision as recorded, together with its evidence ledger entry.
    Status201_TheDecisionAsRecorded
    (models::TriageDecision)
    ,
    /// The body is not JSON (code `invalid_request`).
    Status400_TheBodyIsNotJSON
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No issue in scope has this ID (code `not_found`).
    Status404_NoIssueInScopeHasThisID
    (models::Error)
    ,
    /// Another decision applies than the one that `supersedes` names (code `decision_changed`). Nothing is stored.
    Status409_AnotherDecisionAppliesThanTheOneThat
    (models::Error)
    ,
    /// The body is not `application/json` (code `unsupported_media_type`).
    Status415_TheBodyIsNot
    (models::Error)
    ,
    /// The status or scope is not one that can be recorded, the status needs a justification, the justification or `supersedes` is not valid, or the body has another field (code `invalid_decision`). Nothing is stored.
    Status422_TheStatusOrScopeIsNotOneThatCanBeRecorded
    (models::Error)
}




/// Triage
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Triage<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Record how an issue is handled; the decision supersedes the one that applied until now.
    ///
    /// RecordDecision - POST /api/v1/findings/{id}/decisions
    async fn record_decision(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::RecordDecisionPathParams,
            body: &models::TriageDecisionInput,
    ) -> Result<RecordDecisionResponse, E>;
}
