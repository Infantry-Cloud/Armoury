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
pub enum GetMyPreferencesResponse {
    /// The preferences; a user who never saved any gets Light and shortcuts on.
    Status200_ThePreferences
    (models::Preferences)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum UpdateMyPreferencesResponse {
    /// The stored preferences.
    Status200_TheStoredPreferences
    (models::Preferences)
    ,
    /// The body is not a valid preferences object (code `invalid_request`).
    Status400_TheBodyIsNotAValidPreferencesObject
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Preferences
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Preferences<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Report the preferences of the signed-in user (defaults when none are saved).
    ///
    /// GetMyPreferences - GET /api/v1/me/preferences
    async fn get_my_preferences(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetMyPreferencesResponse, E>;

    /// Replace the preferences of the signed-in user.
    ///
    /// UpdateMyPreferences - PUT /api/v1/me/preferences
    async fn update_my_preferences(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &models::Preferences,
    ) -> Result<UpdateMyPreferencesResponse, E>;
}
