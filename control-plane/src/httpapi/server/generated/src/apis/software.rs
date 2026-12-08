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
pub enum CheckArtifactResponse {
    /// Queued. A new SBOM run is queued, its waiting SBOM and scan jobs are due now, and `artifact.check_requested` names who asked.
    Status202_Queued
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetArtifactResponse {
    /// The software and how its answer was made.
    Status200_TheSoftwareAndHowItsAnswerWasMade
    (models::ArtifactDetail)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListArtifactAuditTrailResponse {
    /// One page of ledger entries, newest first.
    Status200_OnePageOfLedgerEntries
    (models::AuditEntryList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListArtifactPackagesResponse {
    /// One page of distinct packages, by name, version, type and purl.
    Status200_OnePageOfDistinctPackages
    (models::ArtifactPackageList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ListArtifactsResponse {
    /// One page of software, by name, version and ID.
    Status200_OnePageOfSoftware
    (models::ArtifactList)
    ,
    /// The cursor or limit is not valid (code `invalid_request`).
    Status400_TheCursorOrLimitIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum RetryConnectionResponse {
    /// Queued. The connection's enumeration is due now.
    Status202_Queued
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No connection has this ID (code `not_found`).
    Status404_NoConnectionHasThisID
    (models::Error)
}




/// Software
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Software<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Check one piece of software again through the same SBOM and scan jobs.
    ///
    /// CheckArtifact - POST /api/v1/artifacts/{id}/checks
    async fn check_artifact(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::CheckArtifactPathParams,
    ) -> Result<CheckArtifactResponse, E>;

    /// One piece of software with its packages, failure, trend and provenance.
    ///
    /// GetArtifact - GET /api/v1/artifacts/{id}
    async fn get_artifact(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::GetArtifactPathParams,
    ) -> Result<GetArtifactResponse, E>;

    /// List the evidence ledger entries of one piece of software, newest first.
    ///
    /// ListArtifactAuditTrail - GET /api/v1/artifacts/{id}/audit-trail
    async fn list_artifact_audit_trail(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::ListArtifactAuditTrailPathParams,
      query_params: &models::ListArtifactAuditTrailQueryParams,
    ) -> Result<ListArtifactAuditTrailResponse, E>;

    /// List the packages of one piece of software's SBOM.
    ///
    /// ListArtifactPackages - GET /api/v1/artifacts/{id}/packages
    async fn list_artifact_packages(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::ListArtifactPackagesPathParams,
      query_params: &models::ListArtifactPackagesQueryParams,
    ) -> Result<ListArtifactPackagesResponse, E>;

    /// List the software in scope with its state, step and issue count.
    ///
    /// ListArtifacts - GET /api/v1/artifacts
    async fn list_artifacts(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ListArtifactsQueryParams,
    ) -> Result<ListArtifactsResponse, E>;

    /// Enumerate a connection again now, after a failure.
    ///
    /// RetryConnection - POST /api/v1/connections/{id}/retries
    async fn retry_connection(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      path_params: &models::RetryConnectionPathParams,
    ) -> Result<RetryConnectionResponse, E>;
}
