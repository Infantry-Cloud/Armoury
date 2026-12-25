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
pub enum ExportVexResponse {
    /// The document, OpenVEX 0.2.0 or CycloneDX 1.6 JSON as its published schema describes it.
    Status200_TheDocument
    (crate::types::Object)
    ,
    /// The format or the ID is not valid (code `invalid_request`).
    Status400_TheFormatOrTheIDIsNotValid
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// No software in scope has this ID (code `not_found`).
    Status404_NoSoftwareInScopeHasThisID
    (models::Error)
    ,
    /// No finding in the scope is reviewed, so there is no document (code `no_decisions`).
    Status409_NoFindingInTheScopeIsReviewed
    (models::Error)
}




/// Vex
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Vex<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Export the review decisions of the fleet or of one piece of software as a VEX document.
    ///
    /// ExportVex - GET /api/v1/vex
    async fn export_vex(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
      query_params: &models::ExportVexQueryParams,
    ) -> Result<ExportVexResponse, E>;
}
