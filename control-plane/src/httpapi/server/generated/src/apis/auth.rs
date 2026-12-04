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
pub enum CreateSessionResponse {
    /// Signed in; the session cookie is set.
    Status201_SignedIn
    {
        body: models::Session,
        set_cookie:
        Option<
        String
        >
    }
    ,
    /// The body is not a valid sign-in request (code `invalid_request`).
    Status400_TheBodyIsNotAValidSign
    (models::Error)
    ,
    /// The username or password is wrong (code `invalid_credentials`).
    Status401_TheUsernameOrPasswordIsWrong
    (models::Error)
    ,
    /// Too many sign-in attempts for the username or the address (code `too_many_attempts`).
    Status429_TooManySign
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum DeleteCurrentSessionResponse {
    /// Signed out; the cookie is cleared.
    Status204_SignedOut
    {
        set_cookie:
        Option<
        String
        >
    }
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum GetMeResponse {
    /// The signed-in user.
    Status200_TheSigned
    (models::User)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Auth
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Auth<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Sign in with a username and password and receive a session cookie.
    ///
    /// CreateSession - POST /api/v1/sessions
    async fn create_session(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
            body: &models::SignIn,
    ) -> Result<CreateSessionResponse, E>;

    /// Sign out; the session ends and the cookie is cleared.
    ///
    /// DeleteCurrentSession - DELETE /api/v1/sessions/current
    async fn delete_current_session(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<DeleteCurrentSessionResponse, E>;

    /// Report the signed-in user.
    ///
    /// GetMe - GET /api/v1/me
    async fn get_me(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<GetMeResponse, E>;
}
