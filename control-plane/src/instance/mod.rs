//! Instance capability: the deployment configuration that the API reports read-only (air-gap mode, OIDC).

use armoury_httpapi::{
    apis::instance::{GetInstanceResponse, Instance},
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use crate::httpapi::Api;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ARMOURY_AIR_GAPPED must be true or false, got {0:?}")]
    InvalidAirGapped(String),
}

/// `ARMOURY_AIR_GAPPED` (Helm value `airGapped`); unset means false. No API operation changes it.
pub fn air_gapped_from_env() -> Result<bool, Error> {
    match std::env::var("ARMOURY_AIR_GAPPED")
        .unwrap_or_default()
        .as_str()
    {
        "" | "false" => Ok(false),
        "true" => Ok(true),
        other => Err(Error::InvalidAirGapped(other.to_owned())),
    }
}

#[async_trait]
impl Instance for Api {
    async fn get_instance(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<GetInstanceResponse, ()> {
        Ok(GetInstanceResponse::Status200_TheDeploymentConfiguration(
            models::Instance::new(self.air_gapped, self.auth.oidc_enabled()),
        ))
    }
}
