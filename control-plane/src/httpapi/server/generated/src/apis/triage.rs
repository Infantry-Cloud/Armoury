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
pub enum ListFindingPlacesResponse {
    /// Every place, by name and version (the fleet at most, so no pages).
    Status200_EveryPlace
    (models::FindingPlaceReviewList)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No finding group in scope has this ID (code `not_found`).
    Status404_NoFindingGroupInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum RecordDecisionResponse {
    /// The decision as recorded, together with its evidence ledger entry.
    Status201_TheDecisionAsRecorded
    (models::RecordedDecision)
    ,
    /// The body is not JSON (code `invalid_request`).
    Status400_TheBodyIsNotJSON
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No finding group in scope has this ID (code `not_found`).
    Status404_NoFindingGroupInScopeHasThisID
    (models::Error)
    ,
    /// Another decision of the same scope applies than the one that `supersedes` names (code `decision_changed`). Nothing is stored.
    Status409_AnotherDecisionOfTheSameScopeAppliesThanTheOneThat
    (models::Error)
    ,
    /// The body is not `application/json` (code `unsupported_media_type`).
    Status415_TheBodyIsNot
    (models::Error)
    ,
    /// The status or scope is not one that can be recorded, the status needs a justification, the justification or `supersedes` is not valid, `artifact_id` does not go with the scope or names software without the finding, or the body has another field (code `invalid_decision`). Nothing is stored.
    Status422_TheStatusOrScopeIsNotOneThatCanBeRecorded
    (models::Error)
}




/// Triage
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Triage<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// List the places of a finding group, each with the review status that applies there.
    ///
    /// ListFindingPlaces - GET /api/v1/findings/{id}/places
    async fn list_finding_places(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::ListFindingPlacesPathParams,
    ) -> Result<ListFindingPlacesResponse, E>;

    /// Record how a finding group is handled; the decision supersedes the last one of its scope.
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
