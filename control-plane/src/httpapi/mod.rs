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
use http::{Method, StatusCode, header::CONTENT_TYPE};
use tower_http::services::{ServeDir, ServeFile};
use tracing::Instrument;

use crate::{
    auth::{self, Auth},
    health::Readiness,
};

/// The sign-in operation (`createSession`), the only one under the address limit.
const SIGN_IN_PATH: &str = "/api/v1/sessions";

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

fn envelope(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(error_body(code, message))).into_response()
}

/// The API under `/api`, and the web app (with `index.html` as the SPA fallback) everywhere else.
/// Serve it with `ConnectInfo<SocketAddr>`: the sign-in address limit keys on the TCP peer.
pub fn router(web_root: &Path, api: Api) -> Router {
    let web_app = ServeDir::new(web_root).fallback(ServeFile::new(web_root.join("index.html")));
    let auth = api.auth.clone();
    armoury_httpapi::server::new(Arc::new(api))
        .layer(middleware::map_response(error_envelopes))
        .layer(middleware::from_fn_with_state(
            auth,
            limit_sign_in_by_address,
        ))
        // `{*rest}` needs a non-empty segment, so `/api` and `/api/` get their own 404 routes.
        .route("/api", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/{*rest}", any(|| async { StatusCode::NOT_FOUND }))
        .fallback_service(web_app)
}

/// Adds the envelope to the generated router's bare errors: the empty 401 of a missing session,
/// and the plain-text 400 or 422 of a bad body, whose text can echo the submitted password.
async fn error_envelopes(response: Response) -> Response {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED && response.body().size_hint().exact() == Some(0) {
        return envelope(status, "unauthenticated", "Sign in to continue.");
    }
    let is_json = response
        .headers()
        .get(CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"application/json"));
    if matches!(
        status,
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY
    ) && !is_json
    {
        return envelope(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "The request is not valid.",
        );
    }
    response
}

/// Counts each sign-in attempt against its TCP peer address; `X-Forwarded-For` and `Forwarded`
/// are ignored, so behind a proxy every client shares the proxy's address.
async fn limit_sign_in_by_address(
    State(auth): State<Auth>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() != Method::POST || request.uri().path() != SIGN_IN_PATH {
        return next.run(request).await;
    }
    let (mut parts, body) = request.into_parts();
    let peer = ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await;
    let request = Request::from_parts(parts, body);
    let Ok(ConnectInfo(peer)) = peer else {
        tracing::error!(
            "the sign-in request has no peer address; the server is not serving with ConnectInfo"
        );
        return internal_error();
    };
    // An IPv4 client of a dual-stack listener has the same bucket as on an IPv4 listener.
    let address = peer.ip().to_canonical();
    if !auth.admit_address(address) {
        tracing::warn!(%address, outcome = "too_many_attempts", "sign-in refused: the address limit is reached");
        return envelope(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            auth::TOO_MANY_ATTEMPTS,
        );
    }
    next.run(request)
        .instrument(tracing::info_span!("sign_in", %address))
        .await
}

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

    const PEER: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 40000);

    /// An `Api` whose database and object store these tests never contact.
    fn api(address_attempts: usize) -> Api {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy_with(sqlx::postgres::PgConnectOptions::new());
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
            auth: Auth::new(config, pool),
        }
    }

    /// A temporary web root that is removed when the test drops it.
    struct WebRoot(std::path::PathBuf);

    impl Drop for WebRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A router whose web root holds only an `index.html`, as served with a fixed peer address.
    fn app(test: &str, address_attempts: usize) -> (Router, WebRoot) {
        let root =
            std::env::temp_dir().join(format!("armoury-httpapi-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("index.html"), "<title>Armoury</title>").unwrap();
        let app = router(&root, api(address_attempts)).layer(MockConnectInfo(PEER));
        (app, WebRoot(root))
    }

    async fn send(
        app: &Router,
        request: http::request::Builder,
        body: &str,
    ) -> (StatusCode, String) {
        let request = request
            .header(HOST, "localhost")
            .header("content-type", "application/json")
            .body(Body::from(body.to_owned()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn get(test: &str, uri: &str) -> (StatusCode, String) {
        let (app, _root) = app(test, 20);
        send(&app, Request::get(uri), "").await
    }

    fn code(body: &str) -> String {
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
            let (status, _) = get(test, uri).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        }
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
