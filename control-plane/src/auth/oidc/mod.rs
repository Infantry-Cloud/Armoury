//! OIDC sign-in: the flow cookie and the authorization code flow with PKCE, `state` and `nonce`.

mod config;

use std::time::Duration;

use armoury_httpapi::models::{FinishOidcSignInQueryParams, Role};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, HttpRequest, HttpResponse, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, RequestTokenError, Scope,
    core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata},
};
use serde_json::{Map, Value};

use super::{Error, digest, same_digest};
pub use config::Config;
use config::claim_values;

/// The cookie that carries `state`, `nonce` and the PKCE verifier from authorize to callback.
pub const FLOW_COOKIE: &str = "__Host-armoury-oidc";
const FLOW_MAX_AGE_SECONDS: u64 = 600;
const IDP_TIMEOUT: Duration = Duration::from_secs(10);

/// The `?error=` codes of the sign-in page.
pub const NO_ROLE: &str = "no_role";
pub const IDP_UNAVAILABLE: &str = "idp_unavailable";
pub const OIDC_FAILED: &str = "oidc_failed";

/// The flow state of one sign-in, as the flow cookie holds it.
struct Flow {
    state: String,
    nonce: String,
    verifier: String,
}

impl Flow {
    /// Base64url values joined by `.`, which base64url never contains.
    fn set_cookie(&self) -> String {
        flow_cookie(
            &format!("{}.{}.{}", self.state, self.nonce, self.verifier),
            FLOW_MAX_AGE_SECONDS,
        )
    }

    fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split('.');
        let (state, nonce, verifier) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || [state, nonce, verifier].iter().any(|part| part.is_empty()) {
            return None;
        }
        Some(Self {
            state: state.to_owned(),
            nonce: nonce.to_owned(),
            verifier: verifier.to_owned(),
        })
    }
}

fn flow_cookie(value: &str, max_age: u64) -> String {
    format!("{FLOW_COOKIE}={value}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={max_age}")
}

/// `Set-Cookie` that removes the flow cookie.
pub fn clear_flow_cookie() -> String {
    flow_cookie("", 0)
}

/// A 303 answer of an OIDC step.
#[derive(Debug)]
pub struct Redirect {
    pub location: String,
    pub set_cookie: Option<String>,
}

impl Redirect {
    pub fn refused(code: &str) -> Self {
        Self {
            location: format!("/sign-in?error={code}"),
            set_cookie: None,
        }
    }
}

/// The user that a verified ID token names.
#[derive(Debug)]
pub struct Identity {
    pub user_id: String,
    pub username: String,
    pub role: Role,
}

/// The OIDC client; it contacts the IdP only within a sign-in step.
#[derive(Debug)]
pub struct Oidc {
    pub config: Config,
    http: reqwest::Client,
}

impl Oidc {
    pub fn new(config: Config) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(IDP_TIMEOUT)
            .no_proxy()
            .build()
            .map_err(Error::IdpClient)?;
        Ok(Self { config, http })
    }

    /// Fetches discovery and JWKS; an IdP outage stops only this sign-in.
    async fn discover(&self) -> Option<CoreProviderMetadata> {
        let http = |request| send(self.http.clone(), request);
        match CoreProviderMetadata::discover_async(self.config.issuer.clone(), &http).await {
            Ok(metadata) => Some(metadata),
            Err(error) => {
                tracing::warn!(
                    error = with_causes(&error),
                    issuer = self.config.issuer.as_str(),
                    outcome = IDP_UNAVAILABLE,
                    "OIDC discovery failed"
                );
                None
            }
        }
    }

    /// The redirect to the IdP with PKCE (S256), `state` and `nonce`, and the flow cookie.
    pub async fn start(&self) -> Redirect {
        let Some(metadata) = self.discover().await else {
            return Redirect::refused(IDP_UNAVAILABLE);
        };
        let client = CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(self.config.client_id.clone()),
            None,
        )
        .set_redirect_uri(self.config.redirect_url.clone());
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let scopes = self
            .config
            .scopes
            .iter()
            .filter(|scope| *scope != "openid")
            .map(|scope| Scope::new(scope.clone()));
        let (url, state, nonce) = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scopes(scopes)
            .set_pkce_challenge(challenge)
            .url();
        let flow = Flow {
            state: state.secret().clone(),
            nonce: nonce.secret().clone(),
            verifier: verifier.secret().clone(),
        };
        Redirect {
            location: url.to_string(),
            set_cookie: Some(flow.set_cookie()),
        }
    }

    /// Checks the callback against the flow cookie, exchanges the code and verifies the ID token.
    /// The error is the sign-in page code; logs never hold a code, token or flow value.
    pub async fn finish(
        &self,
        query: &FinishOidcSignInQueryParams,
        flow_cookie: Option<&str>,
    ) -> Result<Identity, &'static str> {
        let refuse = |reason: &str| {
            tracing::warn!(reason, outcome = OIDC_FAILED, "OIDC sign-in refused");
            OIDC_FAILED
        };
        let Some(flow) = flow_cookie.and_then(Flow::parse) else {
            return Err(refuse("no valid flow cookie"));
        };
        if let Some(error) = &query.error {
            let error: String = error.chars().take(64).collect();
            tracing::warn!(
                idp_error = error,
                outcome = OIDC_FAILED,
                "the IdP refused the sign-in"
            );
            return Err(OIDC_FAILED);
        }
        let state_matches = query
            .state
            .as_deref()
            .is_some_and(|state| same_digest(&digest(state), &digest(&flow.state)));
        if !state_matches {
            return Err(refuse("the state does not match the flow cookie"));
        }
        let Some(code) = &query.code else {
            return Err(refuse("the callback has no code"));
        };

        let metadata = self.discover().await.ok_or(IDP_UNAVAILABLE)?;
        let client = CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(self.config.client_id.clone()),
            self.config.client_secret.clone().map(ClientSecret::new),
        )
        .set_redirect_uri(self.config.redirect_url.clone());
        let http = |request| send(self.http.clone(), request);
        let exchange = client
            .exchange_code(AuthorizationCode::new(code.clone()))
            .map_err(|_| refuse("the IdP has no token endpoint"))?
            .set_pkce_verifier(PkceCodeVerifier::new(flow.verifier))
            .request_async(&http)
            .await;
        let token = match exchange {
            Ok(token) => token,
            Err(RequestTokenError::ServerResponse(response)) => {
                let reason = format!("the IdP refused the code: {}", response.error());
                return Err(refuse(&reason));
            }
            // NOTE: a transport error and its causes hold the URL, never the code or a token.
            Err(RequestTokenError::Request(error)) => {
                tracing::warn!(
                    error = with_causes(&error),
                    outcome = IDP_UNAVAILABLE,
                    "the token endpoint did not answer"
                );
                return Err(IDP_UNAVAILABLE);
            }
            Err(error) => {
                let reason = format!("the code exchange failed: {error}");
                return Err(refuse(&reason));
            }
        };
        let Some(id_token) = token.extra_fields().id_token() else {
            return Err(refuse("the token response has no ID token"));
        };
        let claims = id_token
            .claims(&client.id_token_verifier(), &Nonce::new(flow.nonce))
            .map_err(|error| refuse(&format!("the ID token is not valid: {error}")))?;
        let subject = claims.subject().as_str().to_owned();
        // NOTE: the signature above covers this payload, so its other claims are verified too.
        let payload = payload_claims(&id_token.to_string())
            .ok_or_else(|| refuse("the ID token payload is not a JSON object"))?;

        let username = [self.config.username_claim.as_str(), "email"]
            .iter()
            .find_map(|name| {
                payload
                    .get(*name)
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or(&subject)
            .to_owned();
        let values = claim_values(payload.get(&self.config.role_claim));
        let Some(role) = self.config.roles.role_for(&values) else {
            tracing::warn!(
                username,
                claim = self.config.role_claim,
                values = ?values,
                outcome = NO_ROLE,
                "OIDC sign-in refused: no claim value maps to a role"
            );
            return Err(NO_ROLE);
        };
        Ok(Identity {
            user_id: format!("{}#{subject}", self.config.issuer.as_str()),
            username,
            role,
        })
    }
}

/// An error with its sources: the first text of an IdP error ("Request failed") names no cause.
fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

fn payload_claims(token: &str) -> Option<Map<String, Value>> {
    let payload = token.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
}

/// The `openidconnect` HTTP client over reqwest: no redirects, a 10 s timeout.
async fn send(http: reqwest::Client, request: HttpRequest) -> Result<HttpResponse, reqwest::Error> {
    let response = http.execute(reqwest::Request::try_from(request)?).await?;
    let (status, headers) = (response.status(), response.headers().clone());
    let mut answer = http::Response::new(response.bytes().await?.to_vec());
    *answer.status_mut() = status;
    *answer.headers_mut() = headers;
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_cookie_round_trips_and_malformed_values_are_refused() {
        let flow = Flow {
            state: "s".repeat(22),
            nonce: "n".repeat(22),
            verifier: "v".repeat(43),
        };
        let header = flow.set_cookie();
        let (pair, attributes) = header.split_once("; ").unwrap();
        assert_eq!(
            attributes,
            "HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=600"
        );
        let parsed = Flow::parse(pair.strip_prefix("__Host-armoury-oidc=").unwrap()).unwrap();
        assert_eq!(
            (parsed.state, parsed.nonce, parsed.verifier),
            (flow.state, flow.nonce, flow.verifier)
        );
        for value in ["", "a.b", "a.b.c.d", "a..c", ".b.c"] {
            assert!(Flow::parse(value).is_none(), "{value:?}");
        }
        assert_eq!(
            clear_flow_cookie(),
            "__Host-armoury-oidc=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0"
        );
    }
}
