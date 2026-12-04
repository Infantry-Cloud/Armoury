//! HTTP entrypoint: mounts the generated API routes and serves the web app from the same origin.

use std::{net::SocketAddr, path::Path, sync::Arc};

use armoury_httpapi::{apis::ErrorHandler, models};
use async_trait::async_trait;
use axum::{
    Json, Router,
    body::HttpBody,
    extract::{ConnectInfo, FromRequestParts, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::any,
};
use axum_extra::extract::CookieJar;
use headers::Host;
use http::{
    HeaderValue, Method, StatusCode,
    header::{ALLOW, CACHE_CONTROL, CONTENT_TYPE, SET_COOKIE},
};
use tower_http::services::{ServeDir, ServeFile};
use tracing::Instrument;

use crate::{
    auth::{
        self, Auth,
        rbac::{self, Policies, Rbac, RoleSettings},
    },
    evidence,
    health::{Readiness, Storage},
    preferences,
};

/// The password sign-in (`createSession`); it and the OIDC start count against the address limit.
const SIGN_IN_PATH: &str = "/api/v1/sessions";
/// The OIDC sign-in start (`startOidcSignIn`).
const OIDC_AUTHORIZE_PATH: &str = "/api/v1/auth/oidc/authorize";
/// The OIDC sign-in end (`finishOidcSignIn`).
const OIDC_CALLBACK_PATH: &str = "/api/v1/auth/oidc/callback";
/// The sign-out operation (`deleteCurrentSession`).
const SIGN_OUT_PATH: &str = "/api/v1/sessions/current";

/// Implements the API traits generated from `api/openapi.yaml`; each capability module holds
/// the handlers of its own operations.
#[derive(Clone, Debug)]
pub struct Api {
    pub readiness: Readiness,
    pub air_gapped: bool,
    pub auth: Auth,
    pub preferences: preferences::Store,
    pub ledger: evidence::Ledger,
    pub storage: Storage,
}

#[async_trait]
impl ErrorHandler for Api {
    /// A handler failed and has logged why; the client gets the envelope without the cause.
    async fn handle_error(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _error: (),
    ) -> Result<Response, StatusCode> {
        Ok(internal_error())
    }
}

fn internal_error() -> Response {
    envelope(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Something went wrong on the server. Try again.",
    )
}

/// The `{error:{code,message}}` envelope of every failed request (ARCH13).
pub fn error_body(code: &str, message: &str) -> models::Error {
    models::Error::new(models::ErrorBody::new(code.to_owned(), message.to_owned()))
}

pub fn envelope(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(error_body(code, message))).into_response()
}

/// The API under `/api`, and the web app (with `index.html` as the SPA fallback) everywhere else.
/// Serve it with `ConnectInfo<SocketAddr>`: the sign-in address limit keys on the TCP peer.
pub fn router(web_root: &Path, api: Api, policies: Policies, settings: RoleSettings) -> Router {
    let auth = api.auth.clone();
    let routes = guarded(
        armoury_httpapi::server::new(Arc::new(api)),
        policies,
        settings,
    )
    .route_layer(middleware::from_fn_with_state(
        auth.clone(),
        rbac::resolve_caller,
    ));
    finish(routes, web_root, auth)
}

/// Adds RBAC to every route so far; the caller layer goes on top of it.
fn guarded(routes: Router, policies: Policies, settings: RoleSettings) -> Router {
    routes.route_layer(middleware::from_fn_with_state(
        Rbac::new(policies, settings),
        rbac::authorize,
    ))
}

/// The `/api` 404 routes (outside RBAC), the shared layers and the web app.
fn finish(routes: Router, web_root: &Path, auth: Auth) -> Router {
    let web_app = ServeDir::new(web_root).fallback(ServeFile::new(web_root.join("index.html")));
    routes
        // `{*rest}` needs a non-empty segment, so `/api` and `/api/` get their own 404 routes.
        .route("/api", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/{*rest}", any(|| async { StatusCode::NOT_FOUND }))
        .layer(middleware::map_response(error_envelopes))
        .layer(middleware::from_fn(sign_out_clears_the_cookie))
        .layer(middleware::from_fn(oidc_callback_clears_the_flow_cookie))
        .layer(middleware::from_fn_with_state(auth, track_peer_address))
        .layer(middleware::map_response(no_store))
        .fallback_service(web_app)
}

/// API answers belong to one user, so no browser or proxy may store them.
async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Adds the envelope to the router's bare errors, for example the empty 401 of a missing session.
async fn error_envelopes(response: Response) -> Response {
    let is_json = response
        .headers()
        .get(CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"application/json"));
    let empty = response.body().size_hint().exact() == Some(0);
    let status = response.status();
    let (status, code, message) = match status {
        StatusCode::UNAUTHORIZED if empty => (status, "unauthenticated", "Sign in to continue."),
        _ if is_json => return response,
        // NOTE: the generated text of a bad body can echo the submitted password.
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => (
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "The request is not valid.",
        ),
        StatusCode::NOT_FOUND => (status, "not_found", "The API has no such resource."),
        StatusCode::METHOD_NOT_ALLOWED => (
            status,
            "method_not_allowed",
            "The resource does not support this method.",
        ),
        StatusCode::PAYLOAD_TOO_LARGE => (
            status,
            "payload_too_large",
            "The request body is too large.",
        ),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => (
            status,
            "unsupported_media_type",
            "Send the request body as application/json.",
        ),
        _ => return response,
    };
    let allow = response.headers().get(ALLOW).cloned();
    let mut replaced = envelope(status, code, message);
    if let Some(allow) = allow {
        replaced.headers_mut().insert(ALLOW, allow);
    }
    replaced
}

/// A sign-out that cannot check its session (401, also on a store error) still removes the cookie.
async fn sign_out_clears_the_cookie(request: Request, next: Next) -> Response {
    let sign_out = request.method() == Method::DELETE && request.uri().path() == SIGN_OUT_PATH;
    let response = next.run(request).await;
    if sign_out && response.status() == StatusCode::UNAUTHORIZED {
        return ([(SET_COOKIE, auth::clear_cookie())], response).into_response();
    }
    response
}

/// Every answer of an OIDC callback ends its flow; with OIDC off (404) there is no flow to end.
async fn oidc_callback_clears_the_flow_cookie(request: Request, next: Next) -> Response {
    let callback = request.uri().path() == OIDC_CALLBACK_PATH;
    let mut response = next.run(request).await;
    if callback && response.status() != StatusCode::NOT_FOUND {
        match HeaderValue::from_str(&auth::clear_flow_cookie()) {
            Ok(clear) => {
                response.headers_mut().append(SET_COOKIE, clear);
            }
            Err(error) => tracing::error!(%error, "the flow cookie cannot be cleared"),
        }
    }
    response
}

/// Puts the TCP peer address in the log span of every API request and counts each sign-in attempt
/// against it; `X-Forwarded-For` and `Forwarded` are ignored, so a proxy's clients share one address.
async fn track_peer_address(State(auth): State<Auth>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    // With OIDC off the start answers 404 and must not use up the budget of the password sign-in.
    let oidc_start = auth.oidc_enabled()
        && matches!(*request.method(), Method::GET | Method::HEAD)
        && path == OIDC_AUTHORIZE_PATH;
    let sign_in = (request.method() == Method::POST && path == SIGN_IN_PATH) || oidc_start;
    let (mut parts, body) = request.into_parts();
    let peer = ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await;
    let request = Request::from_parts(parts, body);
    let Ok(ConnectInfo(peer)) = peer else {
        tracing::error!(
            "the API request has no peer address; the server is not serving with ConnectInfo"
        );
        return internal_error();
    };
    // An IPv4 client of a dual-stack listener has the same bucket as on an IPv4 listener.
    let address = peer.ip().to_canonical();
    if sign_in && !auth.admit_address(address) {
        tracing::warn!(%address, outcome = "too_many_attempts", "sign-in refused: the address limit is reached");
        return envelope(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            auth::TOO_MANY_ATTEMPTS,
        );
    }
    next.run(request)
        .instrument(tracing::info_span!("api", %address))
        .await
}

#[cfg(test)]
mod route_test;

#[cfg(test)]
mod tests;
