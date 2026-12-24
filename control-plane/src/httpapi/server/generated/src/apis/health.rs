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
pub enum GetHealthResponse {
    /// The storage sizes, the volume headroom when it is known, and any warnings.
    Status200_TheStorageSizes
    (models::StorageHealth)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetHealthzResponse {
    /// The control plane is serving requests.
    Status200_TheControlPlaneIsServingRequests
    (models::Health)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetReadyzResponse {
    /// The database answers, the schema is current and the bucket exists.
    Status200_TheDatabaseAnswers
    (models::Readiness)
    ,
    /// A dependency is not ready; the message names it. Code `database_unavailable` when the database does not answer, else `not_ready`.
    Status503_ADependencyIsNotReady
    (models::Error)
}




/// Health
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Health<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Report the storage health of the evidence ledger, its history and the database volume.
    ///
    /// GetHealth - GET /api/v1/health
    async fn get_health(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetHealthResponse, E>;

    /// Report that the control plane is serving requests.
    ///
    /// GetHealthz - GET /api/v1/healthz
    async fn get_healthz(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
    ) -> Result<GetHealthzResponse, E>;

    /// Report whether the database, its schema version and the bucket are ready.
    ///
    /// GetReadyz - GET /api/v1/readyz
    async fn get_readyz(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
    ) -> Result<GetReadyzResponse, E>;
}
