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
pub enum GetInstanceResponse {
    /// The deployment configuration.
    Status200_TheDeploymentConfiguration
    (models::Instance)
}




/// Instance
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Instance<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    /// Report the deployment configuration of this instance (read-only).
    ///
    /// GetInstance - GET /api/v1/instance
    async fn get_instance(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
    ) -> Result<GetInstanceResponse, E>;
}
