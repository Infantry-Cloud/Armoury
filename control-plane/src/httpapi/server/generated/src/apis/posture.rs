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
pub enum GetPostureResponse {
    /// The fleet counts, the checking state, the coverage gaps and their provenance.
    Status200_TheFleetCounts
    (models::Posture)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Posture
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Posture<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Report what is checked, what is not and why, and how old the data is.
    ///
    /// GetPosture - GET /api/v1/posture
    async fn get_posture(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetPostureResponse, E>;
}
