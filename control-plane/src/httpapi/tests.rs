//! Router tests: envelopes, the SPA fallback, `no-store`, the 401 answers and the address limit (no database).

use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

use axum::{
    body::{Body, to_bytes},
    extract::connect_info::MockConnectInfo,
};
use http::{Request, header::HOST};
use tower::ServiceExt;

use super::*;
use crate::{
    auth::{
        self, Limits,
        middleware::{OIDC_AUTHORIZE_PATH, SIGN_IN_PATH},
    },
    blob,
};

pub(super) const PEER: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 40000);
/// A sign-in that always fails: the password is random (see `api`).
const WRONG_SIGN_IN: &str = r#"{"username":"admin","password":"wrong"}"#;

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
    // No test here signs in, so the password is a random value that nothing else knows.
    let mut password = [0; 16];
    getrandom::fill(&mut password).unwrap();
    let config = auth::Config::new(
        "admin".to_owned(),
        &hex::encode(password),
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
    )
    .unwrap();
    let feeds = crate::feeds::Feeds::open(
        &std::env::temp_dir().join(format!("armoury-httpapi-feeds-{}", std::process::id())),
        "grype".into(),
        false,
        pool.clone(),
    )
    .unwrap();
    let queue = riverqueue::Client::builder(crate::postgres::queue_database(pool.clone()).unwrap())
        .build()
        .unwrap();
    let agents = crate::agentgw::Config {
        listen: "127.0.0.1:0".parse().unwrap(),
        certificate_lifetime: Duration::from_secs(3600),
        token_lifetime: Duration::from_secs(3600),
        stale_after: Duration::from_secs(300),
        disconnected_after: Duration::from_secs(3600),
        operator: None,
    };
    let inventory = crate::inventory::Inventory::new(
        crate::inventory::Store::new(pool.clone()),
        crate::keyring::MasterKeys::new(&hex::encode(password), None).unwrap(),
        crate::inventory::Endpoints {
            http: reqwest::Client::new(),
            ecr: None,
            artifact_registry: reqwest::Url::parse("http://127.0.0.1:9").unwrap(),
            google_token: reqwest::Url::parse("http://127.0.0.1:9").unwrap(),
            docker_hub: reqwest::Url::parse("http://127.0.0.1:9").unwrap(),
            provider_registry: None,
        },
        store.clone(),
    );
    Api {
        readiness: Readiness::new(pool.clone(), store.clone(), "127.0.0.1:9".to_owned(), 1),
        air_gapped: false,
        agent_address: String::new(),
        auth: Auth::new(config, pool.clone()).unwrap(),
        preferences: crate::preferences::Store::new(pool.clone()),
        ledger: crate::evidence::Ledger::new(pool.clone(), seal(store.clone())),
        storage: crate::health::Storage::new(
            pool.clone(),
            crate::health::Capacity::Unknown,
            80.0,
            crate::evidence::checkpoint::LastFailure::default(),
        ),
        bundles: crate::feeds::bundle::Importer::from_env(
            feeds.clone(),
            crate::enrichment::Enrichment::new(pool.clone()),
        )
        .unwrap(),
        posture: crate::posture::Posture::new(
            pool.clone(),
            feeds.clone(),
            crate::enrichment::Enrichment::new(pool.clone()),
            minutes,
            agents.clone(),
            crate::posture::freshness::Thresholds::default(),
            crate::enrichment::OsvMode::default(),
        ),
        issues: crate::posture::Issues::new(pool.clone()),
        triage: crate::triage::Triage::new(pool.clone(), store.clone()),
        software: crate::inventory::Software::new(
            pool.clone(),
            queue.clone(),
            feeds,
            crate::enrichment::Enrichment::new(pool.clone()),
            minutes,
            &agents,
            &crate::posture::freshness::Thresholds::default(),
        ),
        agents: crate::agentgw::Gateway::new(
            pool.clone(),
            crate::keyring::MasterKeys::new(&hex::encode(password), None).unwrap(),
            agents.clone(),
        ),
        signatures: crate::inventory::Signatures::unconfigured(inventory.clone()),
        inventory,
        queue,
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
    let root = std::env::temp_dir().join(format!("armoury-httpapi-{test}-{}", std::process::id()));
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

async fn send(app: &Router, request: http::request::Builder, body: &str) -> (StatusCode, String) {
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
    let (status, body) = get("spa", "/findings").await;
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
    for (request, body, what) in [
        (Request::get("/api/v1/healthz"), "", "200"),
        (Request::get("/api/v1/me"), "", "401"),
        (Request::get("/api/v1/nothing-here"), "", "404"),
        (Request::post(SIGN_IN_PATH), WRONG_SIGN_IN, "sign-in"),
        (
            Request::post(SIGN_IN_PATH),
            WRONG_SIGN_IN,
            "address limit 429",
        ),
    ] {
        let (parts, _) = respond(&app, request, body).await;
        let cache_control = parts.headers.get(CACHE_CONTROL);
        assert_eq!(cache_control.unwrap(), "no-store", "{what}");
    }
    let (parts, _) = respond(&app, Request::get("/findings"), "").await;
    assert!(!parts.headers.contains_key(CACHE_CONTROL), "the web app");
}

#[tokio::test]
async fn secured_operations_without_a_valid_session_get_the_401_envelope() {
    let (app, _root) = app("secured", 20);
    let malformed = "armoury_session=not-a-session-id";
    for (request, what) in [
        (Request::get("/api/v1/me"), "no cookie"),
        (Request::delete("/api/v1/sessions/current"), "no cookie"),
        (Request::get("/api/v1/connections"), "no cookie"),
        (
            Request::get("/api/v1/me").header("cookie", malformed),
            "malformed cookie",
        ),
    ] {
        let (status, body) = send(&app, request, "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{what}: {body}");
        assert_eq!(code(&body), "unauthenticated", "{what}");
    }
    // A public operation answers also with a cookie that names no session (an ended session).
    let unknown = format!("armoury_session={}", "0".repeat(64));
    for (cookie, what) in [
        (None, "no cookie"),
        (Some(malformed), "a malformed cookie"),
        (Some(unknown.as_str()), "an unknown session"),
    ] {
        let mut request = Request::get("/api/v1/instance");
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        let (status, body) = send(&app, request, "").await;
        assert_eq!(status, StatusCode::OK, "instance with {what}: {body}");
    }
}

#[tokio::test]
async fn an_oidc_start_with_oidc_off_does_not_count_against_the_address_limit() {
    let (app, _root) = app("oidc-off-limit", 1);
    for method in [Method::GET, Method::HEAD, Method::GET] {
        let request = Request::builder().method(method).uri(OIDC_AUTHORIZE_PATH);
        let (status, body) = send(&app, request, "").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }
    let (status, body) = send(&app, Request::post(SIGN_IN_PATH), WRONG_SIGN_IN).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the budget is whole: {body}"
    );
}

#[tokio::test]
async fn the_address_limit_ignores_forwarded_headers() {
    let (app, _root) = app("address", 2);
    for attempt in 1..=3 {
        let claimed = format!("198.51.100.{attempt}");
        let request = Request::post(SIGN_IN_PATH)
            .header("x-forwarded-for", &claimed)
            .header("forwarded", format!("for={claimed}"));
        let (status, body) = send(&app, request, WRONG_SIGN_IN).await;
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

/// A checkpoint seal that the routing tests never use: a public key only, no private key.
fn seal(store: crate::blob::Store) -> crate::evidence::checkpoint::Seal {
    let public = crate::signing::PublicKey::from_pem(
        "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEl2yGPXdE9Bt9dFeEp2qTcZMk8IXX\n\
         t7YhOo8Proopqk7ebi0dkaWXYDXDY/LNXrR67Y3D+BU0kQLRoc0FdNDGEw==\n-----END PUBLIC KEY-----\n",
    )
    .unwrap();
    crate::evidence::checkpoint::Seal {
        cosign: crate::signing::Cosign {
            program: "cosign".into(),
            scratch: std::env::temp_dir(),
        },
        trust: crate::signing::Trust::new(&public, Vec::new()),
        store,
    }
}
