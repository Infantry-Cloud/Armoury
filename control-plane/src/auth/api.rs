//! Auth operations of the generated API: sign-in (password and OIDC), sign-out, the user and the auth config.

use armoury_httpapi::{
    apis::{
        CookieAuthentication,
        auth::{
            Auth, CreateSessionResponse, DeleteCurrentSessionResponse, FinishOidcSignInResponse,
            GetAuthConfigResponse, GetMeResponse, StartOidcSignInResponse,
        },
    },
    models,
    types::Nullable,
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use super::{Config, SignIn, oidc, session};
use crate::httpapi::{Api, error_body};

/// The signed-in user of a request, from its session row.
#[derive(Clone, Debug)]
pub struct Claims {
    pub(super) id: session::IdHash,
    /// `<issuer>#<sub>`, or the fixed bootstrap admin ID; keys the user's own rows.
    pub user_id: String,
    pub username: String,
    pub role: models::Role,
}

impl Claims {
    /// `None` for a role that the contract does not know.
    pub(super) fn new(
        id: session::IdHash,
        user_id: String,
        username: String,
        role: &str,
    ) -> Option<Self> {
        let role = role.parse().ok()?;
        Some(Self {
            id,
            user_id,
            username,
            role,
        })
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

    async fn get_auth_config(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Claims,
    ) -> Result<GetAuthConfigResponse, ()> {
        Ok(GetAuthConfigResponse::Status200_TheAuthConfiguration(
            auth_config(&self.auth.config),
        ))
    }

    async fn start_oidc_sign_in(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<StartOidcSignInResponse, ()> {
        Ok(match self.auth.start_oidc().await {
            Some(redirect) => StartOidcSignInResponse::Status303_ToTheIdPWithPKCE {
                location: Some(redirect.location),
                set_cookie: redirect.set_cookie,
            },
            None => StartOidcSignInResponse::Status404_OIDCSign(oidc_off()),
        })
    }

    /// `httpapi` clears the flow cookie on each answer.
    async fn finish_oidc_sign_in(
        &self,
        _method: &Method,
        _host: &Host,
        cookies: &CookieJar,
        query: &models::FinishOidcSignInQueryParams,
    ) -> Result<FinishOidcSignInResponse, ()> {
        let flow = cookies.get(oidc::FLOW_COOKIE).map(|cookie| cookie.value());
        Ok(match self.auth.finish_oidc(query, flow).await {
            Some(redirect) => FinishOidcSignInResponse::Status303_SignedIn {
                location: Some(redirect.location),
                set_cookie: redirect.set_cookie,
            },
            None => FinishOidcSignInResponse::Status404_OIDCSign(oidc_off()),
        })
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

/// Each secret of the auth configuration shows as this value.
const REDACTED: &str = "redacted";

fn oidc_off() -> models::Error {
    error_body("not_found", "OIDC sign-in is not configured.")
}

/// The resolved settings without any secret value.
fn auth_config(config: &Config) -> models::AuthConfig {
    let seconds =
        |duration: std::time::Duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX);
    let count = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
    let (lifetimes, limits) = (config.lifetimes, config.limits);
    let oidc = config.oidc.as_ref().map(|oidc: &oidc::Config| {
        let mut view = models::OidcConfig::new(
            oidc.issuer.as_str().to_owned(),
            oidc.client_id.clone(),
            oidc.redirect_url.as_str().to_owned(),
            oidc.scopes.clone(),
            oidc.username_claim.clone(),
            oidc.role_claim.clone(),
            models::OidcRoleMapping::new(
                oidc.roles.admin.clone(),
                oidc.roles.analyst.clone(),
                oidc.roles.auditor.clone(),
            ),
        );
        view.client_secret = oidc.has_client_secret().then(|| REDACTED.to_owned());
        view
    });
    models::AuthConfig::new(
        models::BootstrapAdminConfig::new(config.username.clone(), REDACTED.to_owned()),
        models::SessionConfig::new(
            seconds(lifetimes.idle_timeout),
            seconds(lifetimes.max_lifetime),
        ),
        models::SignInLimitsConfig::new(
            count(limits.username_failures),
            seconds(limits.username_window),
            seconds(limits.username_block),
            count(limits.address_attempts),
            seconds(limits.address_window),
        ),
        oidc.map_or(Nullable::Null, Nullable::Present),
    )
}
