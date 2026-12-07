//! Registry tests against a stub registry: catalog pages, the token exchange, tags and digests.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use armoury_httpapi::models::{AuthType, DiscoveryMode};
use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};

use super::*;
use crate::inventory::{
    Credentials, Target,
    discovery::{Cursor, Session},
    providers::ProviderTarget,
    stub_server::{endpoints, serve},
};

pub(super) const PASSWORD: &str = "stub-password";
const CATALOG_TOKEN: &str = "catalog-token";

struct Stub {
    base: String,
    /// None: the registry has no catalog endpoint.
    catalog: Option<Vec<&'static str>>,
    /// Tags as (repository, tag, digest).
    tags: Vec<(&'static str, &'static str, String)>,
    authenticated: bool,
}

fn digest(byte: char) -> String {
    format!("sha256:{}", byte.to_string().repeat(64))
}

fn respond(status: StatusCode, headers: &[(&str, String)], body: String) -> Response {
    let mut response = Response::builder().status(status);
    for (name, value) in headers {
        response = response.header(*name, value);
    }
    response.body(Body::from(body)).unwrap()
}

fn query(request: &Request) -> Vec<(String, String)> {
    Url::parse(&format!("http://stub{}", request.uri()))
        .unwrap()
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

/// The distribution API: Bearer auth when `authenticated`, the catalog, tags/list and manifest HEAD.
async fn registry(State(stub): State<Arc<Stub>>, request: Request) -> Response {
    let path = request.uri().path().to_owned();
    let params = query(&request);
    let param = |name: &str| {
        params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let headers: &HeaderMap = request.headers();
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if path == "/token" {
        let expected = format!("Basic {}", STANDARD.encode(format!("reader:{PASSWORD}")));
        if bearer.as_deref() != Some(expected.as_str()) {
            return respond(StatusCode::UNAUTHORIZED, &[], String::new());
        }
        let token = if param("scope").as_deref() == Some("registry:catalog:*") {
            CATALOG_TOKEN
        } else {
            "pull-token"
        };
        return respond(StatusCode::OK, &[], format!(r#"{{"token":"{token}"}}"#));
    }
    if stub.authenticated && bearer.is_none_or(|value| !value.starts_with("Bearer ")) {
        let challenge = format!(r#"Bearer realm="{}/token",service="stub""#, stub.base);
        return respond(
            StatusCode::UNAUTHORIZED,
            &[("www-authenticate", challenge)],
            String::new(),
        );
    }
    if path == "/v2/" {
        return respond(StatusCode::OK, &[], "{}".to_owned());
    }
    if path == "/v2/_catalog" {
        let Some(catalog) = &stub.catalog else {
            return respond(StatusCode::NOT_FOUND, &[], "404 page not found".to_owned());
        };
        let n: usize = param("n").unwrap().parse().unwrap();
        let last = param("last").unwrap_or_default();
        let after: Vec<&str> = catalog
            .iter()
            .copied()
            .filter(|name| *name > last.as_str())
            .collect();
        let page: Vec<&str> = after.iter().copied().take(n).collect();
        let mut headers = Vec::new();
        if after.len() > n {
            let link = format!(
                r#"</v2/_catalog?last={}&n={n}>; rel="next""#,
                page.last().unwrap()
            );
            headers.push(("link", link));
        }
        let body = serde_json::json!({"repositories": page}).to_string();
        return respond(StatusCode::OK, &headers, body);
    }
    let rest = path.trim_start_matches("/v2/");
    if let Some(repository) = rest.strip_suffix("/tags/list") {
        let tags: Vec<&str> = stub
            .tags
            .iter()
            .filter(|(name, ..)| *name == repository)
            .map(|(_, tag, _)| *tag)
            .collect();
        if tags.is_empty() {
            let body =
                r#"{"errors":[{"code":"NAME_UNKNOWN","message":"repository name not known"}]}"#;
            return respond(StatusCode::NOT_FOUND, &[], body.to_owned());
        }
        let body = serde_json::json!({"name": repository, "tags": tags}).to_string();
        return respond(StatusCode::OK, &[], body);
    }
    if let Some((repository, tag)) = rest.split_once("/manifests/")
        && request.method() == Method::HEAD
        && let Some((.., digest)) = stub
            .tags
            .iter()
            .find(|(name, candidate, _)| *name == repository && *candidate == tag)
    {
        return respond(
            StatusCode::OK,
            &[("docker-content-digest", digest.clone())],
            String::new(),
        );
    }
    // A GET by digest: `c` vanished after its HEAD, `d` is rate-limited, and any other answers a
    // valid Helm manifest that fails its digest (an unreadable manifest).
    if let Some((repository, reference)) = rest.split_once("/manifests/")
        && request.method() == Method::GET
        && stub
            .tags
            .iter()
            .any(|(name, _, digest)| *name == repository && digest == reference)
    {
        let errors =
            |code: &str| format!(r#"{{"errors":[{{"code":"{code}","message":"{code}"}}]}}"#);
        if reference == digest('c') {
            return respond(StatusCode::NOT_FOUND, &[], errors("MANIFEST_UNKNOWN"));
        }
        if reference == digest('d') {
            return respond(
                StatusCode::TOO_MANY_REQUESTS,
                &[],
                errors("TOOMANYREQUESTS"),
            );
        }
        let chart = r#"{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json",
            "config":{"mediaType":"application/vnd.cncf.helm.config.v1+json"},"layers":[]}"#;
        return respond(
            StatusCode::OK,
            &[("docker-content-digest", reference.to_owned())],
            chart.to_owned(),
        );
    }
    respond(StatusCode::NOT_FOUND, &[], String::new())
}

pub(super) async fn start(catalog: Option<Vec<&'static str>>, authenticated: bool) -> Url {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    // The stub needs its own address for the realm, so the port is chosen before it serves.
    let tags = vec![
        ("team/app", "1", digest('a')),
        ("team/app", "latest", digest('a')),
        ("team/app", "2", digest('b')),
        ("team/odd", "gone", digest('c')),
        ("team/odd", "kept", digest('a')),
        ("team/limited", "1", digest('d')),
    ];
    let stub = Arc::new(Stub {
        base: base.clone(),
        catalog,
        tags,
        authenticated,
    });
    let router = Router::new().fallback(registry).with_state(stub);
    let listener = tokio::net::TcpListener::bind(base.trim_start_matches("http://"))
        .await
        .unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Url::parse(&base).unwrap()
}

pub(super) const CATALOG: [&str; 6] = ["a", "b", "c", "team/x", "team/y", "z"];

pub(super) fn target(
    url: &Url,
    mode: DiscoveryMode,
    provider: Option<ProviderTarget>,
    repositories: &[&str],
) -> Target {
    Target {
        kind: armoury_httpapi::models::ConnectionKind::Registry,
        url: url.clone(),
        auth_type: AuthType::Anonymous,
        mode,
        provider,
        repositories: repositories.iter().map(|name| (*name).to_owned()).collect(),
    }
}

#[tokio::test]
async fn one_digest_under_two_tags_is_one_image() {
    let base = start(None, false).await;
    let registry = Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap();
    let index = "application/vnd.oci.image.index.v1+json";
    let known = Known::from([(digest('a'), index.to_owned())]);
    let images = registry.images("team/app", &known).await.unwrap();
    assert_eq!(
        images,
        [
            Image {
                digest: digest('a'),
                tags: vec!["1".to_owned(), "latest".to_owned()],
                media_type: Some(index.to_owned()),
            },
            // Its manifest fails its digest: an image without a media type, read again next run.
            Image {
                digest: digest('b'),
                tags: vec!["2".to_owned()],
                media_type: None,
            },
        ]
    );
    let failure = registry
        .images("team/gone", &Known::new())
        .await
        .unwrap_err();
    assert_eq!(failure.code, FailureCode::NotFound);
}

#[tokio::test]
async fn a_manifest_get_skips_a_vanished_digest_and_fails_on_a_refusal() {
    let base = start(None, false).await;
    let registry = Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap();
    let helm = "application/vnd.cncf.helm.config.v1+json";
    let known = Known::from([(digest('a'), helm.to_owned())]);
    let images = registry.images("team/odd", &known).await.unwrap();
    let digests: Vec<&str> = images.iter().map(|image| image.digest.as_str()).collect();
    assert_eq!(
        digests,
        [digest('a')],
        "a 404 on the GET skips only that digest"
    );
    let failure = registry
        .images("team/limited", &Known::new())
        .await
        .unwrap_err();
    assert_ne!(
        failure.code,
        FailureCode::InvalidResponse,
        "a 429 fails the run, never an image without a media type"
    );
}

#[tokio::test]
async fn a_prefix_reads_the_catalog_from_last_prefix() {
    let base = start(Some(CATALOG.to_vec()), false).await;
    let listed = target(&base, DiscoveryMode::RepositoryList, None, &["team/", "z"]);
    let mut session = Session::open(&listed, &Credentials::default(), &endpoints(&base))
        .await
        .unwrap();
    let first = session
        .next_page(&listed, &Cursor::default())
        .await
        .unwrap();
    assert_eq!(first.repositories, ["team/x", "team/y"]);
    assert!(!first.listed);
    let next = first.next.unwrap();
    assert_eq!(
        next,
        Cursor {
            entry: 1,
            ..Cursor::default()
        }
    );
    let second = session.next_page(&listed, &next).await.unwrap();
    assert_eq!(
        (second.repositories, second.listed, second.next),
        (vec!["z".to_owned()], true, None)
    );
}

/// A registry whose `tags/list` pages hold at most `cap` tags and honour `last` when `pages`;
/// counts the manifest HEADs.
async fn tag_registry(tags: Vec<String>, cap: usize, pages: bool) -> (Url, Arc<AtomicUsize>) {
    let heads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&heads);
    let tags = Arc::new(tags);
    let router = Router::new().fallback(move |request: Request| {
        let (tags, heads) = (Arc::clone(&tags), Arc::clone(&counted));
        async move {
            let path = request.uri().path().to_owned();
            if path.contains("/manifests/") {
                if request.method() == Method::HEAD {
                    heads.fetch_add(1, Ordering::SeqCst);
                }
                return respond(
                    StatusCode::OK,
                    &[("docker-content-digest", digest('a'))],
                    String::new(),
                );
            }
            if path.ends_with("/tags/list") {
                let last = query(&request)
                    .into_iter()
                    .find(|(key, _)| key == "last")
                    .map(|(_, value)| value)
                    .filter(|_| pages)
                    .unwrap_or_default();
                let page: Vec<&String> = tags
                    .iter()
                    .filter(|tag| tag.as_str() > last.as_str())
                    .take(cap)
                    .collect();
                let body = serde_json::json!({"name": "team/app", "tags": page}).to_string();
                return respond(StatusCode::OK, &[], body);
            }
            respond(StatusCode::OK, &[], "{}".to_owned())
        }
    });
    (serve(router).await, heads)
}

#[tokio::test]
async fn tags_page_on_while_a_page_adds_a_tag() {
    let many: Vec<String> = (0..130).map(|index| format!("t{index:03}")).collect();
    let (base, heads) = tag_registry(many.clone(), 50, true).await;
    let registry = Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap();
    let images = registry.images("team/app", &Known::new()).await.unwrap();
    assert_eq!(images.len(), 1);
    assert_eq!(
        images[0].tags, many,
        "a page cap below 100 truncates nothing"
    );
    assert_eq!(heads.load(Ordering::SeqCst), 130);

    // A registry that ignores `last` repeats its first page: read twice, each tag sent one HEAD.
    let few: Vec<String> = ["1", "2", "latest"].map(str::to_owned).to_vec();
    let (base, heads) = tag_registry(few.clone(), 100, false).await;
    let registry = Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap();
    let images = registry.images("team/app", &Known::new()).await.unwrap();
    assert_eq!(images[0].tags, few);
    assert_eq!(heads.load(Ordering::SeqCst), 3, "no duplicate HEAD");
}
