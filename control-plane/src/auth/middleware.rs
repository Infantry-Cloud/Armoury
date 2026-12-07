//! Auth middleware of the API routes: the sign-in address limit, the cookies that sign-out and the
//! OIDC callback clear (moved from `httpapi`, DW-57), and `refuse` for every refused request.

use std::{net::SocketAddr, time::Duration};

use axum::{
    extract::{ConnectInfo, FromRequestParts, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use http::{
    HeaderValue, Method, StatusCode,
    header::{EXPECT, SET_COOKIE},
};
use tracing::Instrument;

use super::{Auth, TOO_MANY_ATTEMPTS, clear_cookie, clear_flow_cookie};
use crate::httpapi::{envelope, internal_error};

/// The password sign-in (`createSession`); it and the OIDC start count against the address limit.
pub const SIGN_IN_PATH: &str = "/api/v1/sessions";
/// The OIDC sign-in start (`startOidcSignIn`).
pub const OIDC_AUTHORIZE_PATH: &str = "/api/v1/auth/oidc/authorize";
/// The OIDC sign-in end (`finishOidcSignIn`).
pub const OIDC_CALLBACK_PATH: &str = "/api/v1/auth/oidc/callback";
/// The sign-out operation (`deleteCurrentSession`).
pub const SIGN_OUT_PATH: &str = "/api/v1/sessions/current";

/// How much of a refused request's body `refuse` reads; a larger body can still reset (no API body is).
const DRAIN_LIMIT: usize = 64 * 1024;
/// How long `refuse` waits for that body.
pub(crate) const DRAIN_WAIT: Duration = Duration::from_secs(2);

/// Reads and drops the unread body of a refused request before the answer goes out.
/// NOTE: a close with unread bytes resets the connection, and the client loses the answer (DW-52).
pub(super) async fn refuse(request: Request, answer: Response) -> Response {
    // A client that waits for `100 Continue` sends no body; reading it would make hyper ask for one.
    if request.headers().contains_key(EXPECT) {
        return answer;
    }
    let body = axum::body::to_bytes(request.into_body(), DRAIN_LIMIT);
    if tokio::time::timeout(DRAIN_WAIT, body).await.is_err() {
        tracing::debug!("the body of a refused request did not arrive in time");
    }
    answer
}

/// A sign-out that cannot check its session (401, also on a store error) still removes the cookie.
pub async fn sign_out_clears_the_cookie(request: Request, next: Next) -> Response {
    let sign_out = request.method() == Method::DELETE && request.uri().path() == SIGN_OUT_PATH;
    let response = next.run(request).await;
    if sign_out && response.status() == StatusCode::UNAUTHORIZED {
        return ([(SET_COOKIE, clear_cookie())], response).into_response();
    }
    response
}

/// Every answer of an OIDC callback ends its flow; with OIDC off (404) there is no flow to end.
pub async fn oidc_callback_clears_the_flow_cookie(request: Request, next: Next) -> Response {
    let callback = request.uri().path() == OIDC_CALLBACK_PATH;
    let mut response = next.run(request).await;
    if callback && response.status() != StatusCode::NOT_FOUND {
        match HeaderValue::from_str(&clear_flow_cookie()) {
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
pub async fn track_peer_address(
    State(auth): State<Auth>,
    request: Request,
    next: Next,
) -> Response {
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
        let answer = envelope(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            TOO_MANY_ATTEMPTS,
        );
        return refuse(request, answer).await;
    }
    next.run(request)
        .instrument(tracing::info_span!("api", %address))
        .await
}
