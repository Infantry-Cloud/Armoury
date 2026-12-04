//! Auth operations of the generated API: sign-in, sign-out, the current user and the cookie check.

use armoury_httpapi::{
    apis::{
        CookieAuthentication,
        auth::{Auth, CreateSessionResponse, DeleteCurrentSessionResponse, GetMeResponse},
    },
    models,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::{SignIn, session};
use crate::httpapi::{Api, error_body};

/// The signed-in user of a request, from its session row.
#[derive(Clone, Debug)]
pub struct Claims {
    pub(super) id: session::IdHash,
    pub username: String,
    pub role: models::Role,
}

impl Claims {
    /// `None` for a role that the contract does not know.
    pub(super) fn new(id: session::IdHash, username: String, role: &str) -> Option<Self> {
        let role = match role {
            "admin" => models::Role::Admin,
            "analyst" => models::Role::Analyst,
            "auditor" => models::Role::Auditor,
            _ => return None,
        };
        Some(Self { id, username, role })
    }
}

#[async_trait]
impl CookieAuthentication for Api {
    type Claims = Claims;

    /// `None` makes the generated router answer 401; `httpapi` adds the error envelope.
    async fn extract_claims_from_cookie(&self, cookies: &CookieJar, key: &str) -> Option<Claims> {
        self.auth.session(cookies.get(key)?.value()).await
    }
}

#[async_trait]
impl Auth for Api {
    type Claims = Claims;

    async fn create_session(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        body: &models::SignIn,
    ) -> Result<CreateSessionResponse, ()> {
        match self.auth.sign_in(&body.username, &body.password).await {
            Ok(SignIn::Created { set_cookie, claims }) => {
                Ok(CreateSessionResponse::Status201_SignedIn {
                    body: models::Session::new(claims.username, claims.role),
                    set_cookie: Some(set_cookie),
                })
            }
            Ok(SignIn::InvalidCredentials) => Ok(
                CreateSessionResponse::Status401_TheUsernameOrPasswordIsWrong(error_body(
                    "invalid_credentials",
                    "The username or password is not correct.",
                )),
            ),
            Ok(SignIn::TooManyAttempts) => Ok(CreateSessionResponse::Status429_TooManySign(
                error_body("too_many_attempts", super::TOO_MANY_ATTEMPTS),
            )),
            Err(error) => {
                tracing::error!(%error, username = body.username, "sign-in failed");
                Err(())
            }
        }
    }

    async fn delete_current_session(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<DeleteCurrentSessionResponse, ()> {
        match self.auth.sign_out(claims).await {
            Ok(()) => Ok(DeleteCurrentSessionResponse::Status204_SignedOut {
                set_cookie: Some(session::clear_cookie()),
            }),
            Err(error) => {
                tracing::error!(%error, username = claims.username, "sign-out failed");
                Err(())
            }
        }
    }

    async fn get_me(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetMeResponse, ()> {
        Ok(GetMeResponse::Status200_TheSigned(models::User::new(
            claims.username.clone(),
            claims.role,
        )))
    }
}
