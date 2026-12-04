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
    health::Readiness,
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
    let sign_in = (request.method() == Method::POST && path == SIGN_IN_PATH)
        || (matches!(*request.method(), Method::GET | Method::HEAD) && path == OIDC_AUTHORIZE_PATH);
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
mod tests {
    use std::{net::Ipv4Addr, time::Duration};

    use axum::{
        body::{Body, to_bytes},
        extract::connect_info::MockConnectInfo,
    };
    use http::{Request, header::HOST};
    use tower::ServiceExt;

    use super::*;
    use crate::{auth::Limits, blob};

    pub(super) const PEER: SocketAddr =
        SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 40000);

    /// An `Api` whose database and object store these tests never reach; a lookup fails fast.
    pub(super) fn api(address_attempts: usize) -> Api {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(200))
            .connect_lazy_with(
                sqlx::postgres::PgConnectOptions::new()
                    .host("127.0.0.1")
                    .port(9),
            );
        let store = blob::Store::new(blob::Config {
            endpoint: "http://127.0.0.1:9".to_owned(),
            bucket: "armoury".to_owned(),
            region: "us-east-1".to_owned(),
            path_style: true,
            access_key_id: "unused".to_owned(),
            secret_access_key: "unused".to_owned(),
        })
        .unwrap();
        let minutes = Duration::from_secs(15 * 60);
        let config = auth::Config::new(
            "admin".to_owned(),
            "the-password",
            auth::Lifetimes {
                idle_timeout: minutes,
                max_lifetime: minutes,
            },
            Limits {
                username_failures: 5,
                username_window: minutes,
                username_block: minutes,
                address_attempts,
                address_window: minutes,
            },
        );
        Api {
            readiness: Readiness::new(pool.clone(), store, "127.0.0.1:9".to_owned(), 1),
            air_gapped: false,
            auth: Auth::new(config, pool).unwrap(),
        }
    }

    /// A temporary web root that is removed when the test drops it.
    pub(super) struct WebRoot(pub(super) std::path::PathBuf);

    impl Drop for WebRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A web root that holds only an `index.html`.
    pub(super) fn web_root(test: &str) -> WebRoot {
        let root =
            std::env::temp_dir().join(format!("armoury-httpapi-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("index.html"), "<title>Armoury</title>").unwrap();
        WebRoot(root)
    }

    /// The router of `serve`, as served with a fixed peer address.
    fn app(test: &str, address_attempts: usize) -> (Router, WebRoot) {
        let root = web_root(test);
        let policies = Policies::generated().unwrap();
        let app = router(
            &root.0,
            api(address_attempts),
            policies,
            RoleSettings::default(),
        )
        .layer(MockConnectInfo(PEER));
        (app, root)
    }

    /// The response head and body; the request body is JSON unless the request names a type.
    pub(super) async fn respond(
        app: &Router,
        mut request: http::request::Builder,
        body: &str,
    ) -> (http::response::Parts, String) {
        let typed = request
            .headers_ref()
            .is_some_and(|headers| headers.contains_key(CONTENT_TYPE));
        if !typed {
            request = request.header(CONTENT_TYPE, "application/json");
        }
        let request = request
            .header(HOST, "localhost")
            .body(Body::from(body.to_owned()))
            .unwrap();
        let (parts, body) = app.clone().oneshot(request).await.unwrap().into_parts();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        (parts, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn send(
        app: &Router,
        request: http::request::Builder,
        body: &str,
    ) -> (StatusCode, String) {
        let (parts, body) = respond(app, request, body).await;
        (parts.status, body)
    }

    async fn get(test: &str, uri: &str) -> (StatusCode, String) {
        let (app, _root) = app(test, 20);
        send(&app, Request::get(uri), "").await
    }

    pub(super) fn code(body: &str) -> String {
        let json: serde_json::Value = serde_json::from_str(body).unwrap();
        json["error"]["code"].as_str().unwrap().to_owned()
    }

    #[tokio::test]
    async fn healthz_reports_ok() {
        let (status, body) = get("healthz", "/api/v1/healthz").await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, r#"{"status":"ok"}"#)
        );
    }

    #[tokio::test]
    async fn client_routes_fall_back_to_the_web_app() {
        let (status, body) = get("spa", "/issues").await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "<title>Armoury</title>")
        );
    }

    #[tokio::test]
    async fn unknown_api_routes_are_not_found() {
        for (test, uri) in [
            ("unknown-api", "/api/v1/nothing-here"),
            ("api-root", "/api"),
            ("api-slash", "/api/"),
        ] {
            let (status, body) = get(test, uri).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(code(&body), "not_found", "{uri}");
        }
    }

    #[tokio::test]
    async fn bare_router_errors_get_the_envelope() {
        let (app, _root) = app("bare-errors", 20);
        let too_large = "x".repeat(3 << 20);
        for (request, body, status, expected) in [
            (
                Request::get(SIGN_IN_PATH),
                "",
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
            ),
            (
                Request::post(SIGN_IN_PATH).header(CONTENT_TYPE, "text/plain"),
                "{}",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
            ),
            (
                Request::post(SIGN_IN_PATH),
                too_large.as_str(),
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
            ),
        ] {
            let (parts, body) = respond(&app, request, body).await;
            assert_eq!(parts.status, status, "{expected}: {body}");
            assert_eq!(code(&body), expected);
            if status == StatusCode::METHOD_NOT_ALLOWED {
                assert_eq!(parts.headers.get(ALLOW).unwrap(), "POST", "Allow is kept");
            }
        }
    }

    #[tokio::test]
    async fn api_answers_are_not_stored_and_the_web_app_is() {
        let (app, _root) = app("no-store", 1);
        let wrong = r#"{"username":"admin","password":"wrong"}"#;
        for (request, body, what) in [
            (Request::get("/api/v1/healthz"), "", "200"),
            (Request::get("/api/v1/me"), "", "401"),
            (Request::get("/api/v1/nothing-here"), "", "404"),
            (Request::post(SIGN_IN_PATH), wrong, "sign-in"),
            (Request::post(SIGN_IN_PATH), wrong, "address limit 429"),
        ] {
            let (parts, _) = respond(&app, request, body).await;
            let cache_control = parts.headers.get(CACHE_CONTROL);
            assert_eq!(cache_control.unwrap(), "no-store", "{what}");
        }
        let (parts, _) = respond(&app, Request::get("/issues"), "").await;
        assert!(!parts.headers.contains_key(CACHE_CONTROL), "the web app");
    }

    #[tokio::test]
    async fn secured_operations_without_a_valid_session_get_the_401_envelope() {
        let (app, _root) = app("secured", 20);
        let malformed = "armoury_session=not-a-session-id";
        for (request, what) in [
            (Request::get("/api/v1/me"), "no cookie"),
            (Request::delete("/api/v1/sessions/current"), "no cookie"),
            (
                Request::get("/api/v1/me").header("cookie", malformed),
                "malformed cookie",
            ),
        ] {
            let (status, body) = send(&app, request, "").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{what}: {body}");
            assert_eq!(code(&body), "unauthenticated", "{what}");
        }
        let (status, _) = send(&app, Request::get("/api/v1/instance"), "").await;
        assert_eq!(status, StatusCode::OK, "instance is public");
    }

    #[tokio::test]
    async fn the_address_limit_ignores_forwarded_headers() {
        let (app, _root) = app("address", 2);
        let wrong = r#"{"username":"admin","password":"wrong"}"#;
        for attempt in 1..=3 {
            let claimed = format!("198.51.100.{attempt}");
            let request = Request::post(SIGN_IN_PATH)
                .header("x-forwarded-for", &claimed)
                .header("forwarded", format!("for={claimed}"));
            let (status, body) = send(&app, request, wrong).await;
            let expected = if attempt <= 2 {
                (StatusCode::UNAUTHORIZED, "invalid_credentials")
            } else {
                (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts")
            };
            assert_eq!(
                (status, code(&body).as_str()),
                expected,
                "attempt {attempt}"
            );
        }
    }
}
