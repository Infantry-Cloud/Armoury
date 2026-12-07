//! The RBAC route test: every route, plus test-only routes, with every caller (no database).

use std::time::Duration;

use armoury_httpapi::models::Role;
use axum::{
    Router,
    extract::{Request, connect_info::MockConnectInfo},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use http::{Request as HttpRequest, StatusCode};

use super::{
    finish, guarded,
    tests::{PEER, api, code, respond, web_root},
};
use crate::auth::{
    middleware::DRAIN_WAIT,
    rbac::{Caller, Policies, Policy, RoleSettings},
};

const CALLER: &str = "x-test-caller";
const SETTING: &str = "test_lower_role";

/// Test-only routes: an admin route, an analyst route, one with a role setting, one for CI tokens.
fn test_policies() -> Vec<Policy> {
    let policy = |id: &str, role, role_setting: Option<&str>, ci_token| Policy {
        method: "GET".to_owned(),
        path: format!("/api/v1/test/{id}"),
        operation_id: id.to_owned(),
        role,
        public: false,
        role_setting: role_setting.map(str::to_owned),
        ci_token,
    };
    vec![
        policy("admin", Role::Admin, None, false),
        policy("analyst", Role::Analyst, None, false),
        policy("analyst-setting", Role::Analyst, Some(SETTING), false),
        policy("analyst-ci", Role::Analyst, None, true),
    ]
}

fn every_policy() -> Vec<Policy> {
    let mut table: Vec<Policy> =
        serde_json::from_str(include_str!("../auth/generated/operations.json")).unwrap();
    table.extend(test_policies());
    table
}

/// Replaces `resolve_caller`: the caller comes from a test header.
async fn test_caller(mut request: Request, next: Next) -> Response {
    let caller = match request.headers().get(CALLER).map(|value| value.as_bytes()) {
        Some(b"admin") => Caller::User(Role::Admin),
        Some(b"analyst") => Caller::User(Role::Analyst),
        Some(b"auditor") => Caller::User(Role::Auditor),
        Some(b"ci") => Caller::CiToken,
        Some(b"unverified-ci") => Caller::UnverifiedCiToken,
        _ => Caller::Anonymous,
    };
    request.extensions_mut().insert(caller);
    next.run(request).await
}

fn app(root: &std::path::Path, settings: RoleSettings) -> Router {
    let api = api(1000);
    let auth = api.auth.clone();
    let mut routes = armoury_httpapi::server::new(std::sync::Arc::new(api));
    for policy in test_policies() {
        routes = routes.route(&policy.path, get(|| async { "ok" }));
    }
    let policies = Policies::new(every_policy()).unwrap();
    let routes = guarded(routes, policies, settings).route_layer(middleware::from_fn(test_caller));
    finish(routes, root, auth).layer(MockConnectInfo(PEER))
}

/// The route template with each `{parameter}` filled in.
fn concrete(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if segment.starts_with('{') {
                "00000000-0000-0000-0000-000000000000"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// admin > analyst > auditor, and the next lower role when the setting is on.
fn admits(policy: &Policy, role: Role, setting_on: bool) -> bool {
    let rank = |role| match role {
        Role::Auditor => 0,
        Role::Analyst => 1,
        Role::Admin => 2,
    };
    // Only `SETTING` is switched; a setting that the app does not know counts as off.
    let lowered = usize::from(setting_on && policy.role_setting.as_deref() == Some(SETTING));
    rank(role) + lowered >= rank(policy.role)
}

#[tokio::test]
async fn every_route_admits_its_role_and_above_and_refuses_every_other_caller() {
    let root = web_root("routes");
    let callers = ["anonymous", "auditor", "analyst", "admin", "ci"];
    let mut wrong = Vec::new();
    for setting_on in [false, true] {
        let app = app(
            &root.0,
            RoleSettings::new([(SETTING.to_owned(), setting_on)]),
        );
        for policy in every_policy() {
            for caller in callers {
                let method = http::Method::from_bytes(policy.method.as_bytes()).unwrap();
                let request = HttpRequest::builder()
                    .method(method)
                    .uri(concrete(&policy.path))
                    .header(CALLER, caller);
                let body = if policy.method == "GET" { "" } else { "{}" };
                let (parts, body) = respond(&app, request, body).await;
                let forbidden = match caller {
                    "anonymous" => false,
                    "ci" => !policy.ci_token,
                    "auditor" => !admits(&policy, Role::Auditor, setting_on),
                    "analyst" => !admits(&policy, Role::Analyst, setting_on),
                    _ => !admits(&policy, Role::Admin, setting_on),
                };
                let unauthenticated = caller == "anonymous" && !policy.public;
                let status = parts.status;
                let envelope_ok = match status {
                    StatusCode::FORBIDDEN => code(&body) == "forbidden",
                    StatusCode::UNAUTHORIZED => code(&body) == "unauthenticated",
                    _ => true,
                };
                let ok = (status == StatusCode::FORBIDDEN) == forbidden
                    && (!unauthenticated || status == StatusCode::UNAUTHORIZED)
                    && envelope_ok;
                if !ok {
                    wrong.push(format!(
                        "{} {} as {caller} (setting {setting_on}): {status} {body}",
                        policy.method, policy.path
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test]
async fn the_test_routes_answer_their_admitted_callers() {
    let root = web_root("test-routes");
    let off = app(&root.0, RoleSettings::default());
    let on = app(&root.0, RoleSettings::new([(SETTING.to_owned(), true)]));
    for (app, path, caller, expected) in [
        (&off, "/api/v1/test/admin", "admin", StatusCode::OK),
        (&off, "/api/v1/test/analyst", "analyst", StatusCode::OK),
        (
            &off,
            "/api/v1/test/analyst-setting",
            "auditor",
            StatusCode::FORBIDDEN,
        ),
        (
            &on,
            "/api/v1/test/analyst-setting",
            "auditor",
            StatusCode::OK,
        ),
        (&off, "/api/v1/test/analyst-ci", "ci", StatusCode::OK),
        (&off, "/api/v1/test/analyst", "ci", StatusCode::FORBIDDEN),
        // TODO(Story 11.1): no token is verified yet, so a Bearer request gets 401 here.
        (
            &off,
            "/api/v1/test/analyst-ci",
            "unverified-ci",
            StatusCode::UNAUTHORIZED,
        ),
    ] {
        let request = HttpRequest::get(path).header(CALLER, caller);
        let (parts, body) = respond(app, request, "").await;
        assert_eq!(parts.status, expected, "{path} as {caller}: {body}");
        if caller == "ci" && expected == StatusCode::FORBIDDEN {
            assert!(
                body.contains("CI token"),
                "the refusal names the cause: {body}"
            );
        }
    }
}

#[tokio::test]
async fn a_route_without_a_policy_is_refused() {
    let root = web_root("no-policy");
    let api = api(20);
    let auth = api.auth.clone();
    let routes = armoury_httpapi::server::new(std::sync::Arc::new(api))
        .route("/api/v1/test/unlisted", get(|| async { "ok" }));
    let policies = Policies::new(every_policy()).unwrap();
    let routes = guarded(routes, policies, RoleSettings::default())
        .route_layer(middleware::from_fn(test_caller));
    let app = finish(routes, &root.0, auth).layer(MockConnectInfo(PEER));
    let request = HttpRequest::get("/api/v1/test/unlisted").header(CALLER, "admin");
    let (parts, body) = respond(&app, request, "").await;
    assert_eq!(parts.status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(code(&body), "forbidden");
}

/// The served test app, and a refused POST as an auditor with `extra` headers and a 2-byte body,
/// of which only the head is sent.
async fn refused_post_head(test: &str, extra: &str) -> tokio::net::TcpStream {
    use tokio::io::AsyncWriteExt;

    let root = web_root(test);
    let app = app(&root.0, RoleSettings::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let head = format!(
        "POST /api/v1/connections HTTP/1.1\r\nHost: localhost\r\n{CALLER}: auditor\r\n{extra}\
         Content-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    stream
}

async fn answer_of(stream: &mut tokio::net::TcpStream) -> String {
    use tokio::io::AsyncReadExt;

    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

/// A refusal reads the request body first: a close with unread bytes resets the connection (DW-52).
#[tokio::test]
async fn a_refusal_waits_for_the_request_body() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut stream = refused_post_head("refusal-body", "").await;
    let mut first = [0_u8; 1];
    let early = tokio::time::timeout(Duration::from_millis(300), stream.read(&mut first)).await;
    assert!(early.is_err(), "the answer came before the body: {early:?}");
    stream.write_all(b"{}").await.unwrap();
    let answer = answer_of(&mut stream).await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}

#[tokio::test]
async fn a_refusal_waits_for_a_missing_body_only_up_to_its_bound() {
    let mut stream = refused_post_head("refusal-no-body", "").await;
    let started = std::time::Instant::now();
    let answer = answer_of(&mut stream).await;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    let waited = started.elapsed();
    assert!(
        (DRAIN_WAIT..DRAIN_WAIT + Duration::from_secs(2)).contains(&waited),
        "{waited:?}"
    );
}

/// A client that waits for `100 Continue` gets the refusal at once and is never asked for its body.
#[tokio::test]
async fn a_refusal_answers_an_expect_continue_request_at_once() {
    let mut stream = refused_post_head("refusal-expect", "Expect: 100-continue\r\n").await;
    let answer = tokio::time::timeout(Duration::from_secs(1), answer_of(&mut stream))
        .await
        .unwrap();
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}
