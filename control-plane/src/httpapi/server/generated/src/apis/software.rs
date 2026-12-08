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




/// Software
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Software<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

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
}
