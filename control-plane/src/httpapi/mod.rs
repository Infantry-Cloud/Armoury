//! HTTP entrypoint: mounts the generated API routes and serves the web app from the same origin.

pub mod cursor;

use std::{path::Path, sync::Arc};

use armoury_httpapi::{apis::ErrorHandler, models};
use async_trait::async_trait;
use axum::{
    Json, Router,
    body::HttpBody,
    middleware,
    response::{IntoResponse, Response},
    routing::any,
};
use axum_extra::extract::CookieJar;
use headers::Host;
use http::{
    HeaderValue, Method, StatusCode,
    header::{ALLOW, CACHE_CONTROL, CONTENT_TYPE},
};
use tower_http::services::{ServeDir, ServeFile};

use crate::{
    agentgw,
    auth::{
        Auth,
        middleware::{
            oidc_callback_clears_the_flow_cookie, sign_out_clears_the_cookie, track_peer_address,
        },
        rbac::{self, Policies, Rbac, RoleSettings},
    },
    evidence,
    feeds::bundle::{self, Importer},
    health::{Readiness, Storage},
    inventory::{Inventory, Signatures, Software},
    posture::{Issues, Posture},
    preferences,
    triage::{self, Triage},
};

/// Implements the API traits generated from `api/openapi.yaml`; each capability module holds
/// the handlers of its own operations.
#[derive(Clone, Debug)]
pub struct Api {
    pub readiness: Readiness,
    pub air_gapped: bool,
    /// The agent port address that the install one-liner dials (`ARMOURY_AGENT_ADDRESS`).
    pub agent_address: String,
    pub auth: Auth,
    pub preferences: preferences::Store,
    pub ledger: evidence::Ledger,
    pub storage: Storage,
    pub inventory: Inventory,
    pub posture: Posture,
    pub issues: Issues,
    /// The review decisions, whose operation runs past the generated route.
    pub triage: Triage,
    pub software: Software,
    /// The signature policy and its checks (Story 4.10).
    pub signatures: Signatures,
    /// Clusters and their enrollment tokens; the agent port shares it.
    pub agents: agentgw::Gateway,
    /// Inserts jobs; the client that works them runs beside the server.
    pub queue: riverqueue::Client,
    /// The offline bundle import, which streams its body past the generated route.
    pub bundles: Importer,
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

pub fn internal_error() -> Response {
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
    let bundles = api.bundles.clone();
    let triage = api.triage.clone();
    let generated = armoury_httpapi::server::new(Arc::new(api))
        .route_layer(middleware::from_fn_with_state(bundles, bundle::take_over))
        .route_layer(middleware::from_fn_with_state(triage, triage::take_over));
    let routes = guarded(generated, policies, settings).route_layer(
        middleware::from_fn_with_state(auth.clone(), rbac::resolve_caller),
    );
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

#[cfg(test)]
mod route_test;

#[cfg(test)]
mod tests;
