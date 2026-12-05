//! Catalog tests against small stub registries: next links, pages without `Link`, refusals and realms.

use armoury_httpapi::models::DiscoveryMode;
use axum::{
    Json, Router,
    extract::Query,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::json;

use super::*;
use crate::inventory::registry::tests::{CATALOG, PASSWORD, start, target};
use crate::inventory::{
    Credentials,
    discovery::Session,
    providers::ProviderTarget,
    stub_server::{endpoints, serve},
};

type Params = Query<Vec<(String, String)>>;

fn param(Query(params): &Params, name: &str) -> Option<String> {
    params
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

/// Every page from the first, as the enumeration follows them.
async fn pages(registry: &mut Registry, n: usize) -> Result<Vec<Vec<String>>, Failure> {
    let mut pages = Vec::new();
    let mut from: Option<String> = None;
    loop {
        let page = registry.catalog(from.as_deref(), n).await?;
        pages.push(page.repositories);
        match page.next {
            Some(next) => from = Some(next),
            None => return Ok(pages),
        }
    }
}

fn anonymous(base: Url) -> Registry {
    Registry::new(base, RegistryAuth::Anonymous, reqwest::Client::new()).unwrap()
}

#[tokio::test]
async fn an_opaque_next_link_is_followed_as_given() {
    let router = Router::new().route(
        "/v2/_catalog",
        get(|query: Params| async move {
            match param(&query, "page").as_deref() {
                None => (
                    [(header::LINK, r#"</v2/_catalog?page=opaque-2>; rel="next""#)],
                    Json(json!({"repositories": ["a", "b"]})),
                )
                    .into_response(),
                Some("opaque-2") => Json(json!({"repositories": ["c"]})).into_response(),
                Some(other) => panic!("unknown page {other}"),
            }
        }),
    );
    let mut registry = anonymous(serve(router).await);
    let first = registry.catalog(None, 2).await.unwrap();
    assert_eq!(first.next.as_deref(), Some("/v2/_catalog?page=opaque-2"));
    assert_eq!(
        pages(&mut registry, 2).await.unwrap(),
        [vec!["a", "b"], vec!["c"]]
    );
}

#[tokio::test]
async fn an_unusable_next_link_is_an_invalid_response() {
    for link in [
        r#"</elsewhere?x=1>; rel="next""#,
        r#"no-brackets; rel="next""#,
    ] {
        let router =
            Router::new().route(
                "/v2/_catalog",
                get(move || async move {
                    ([(header::LINK, link)], Json(json!({"repositories": ["a"]})))
                }),
            );
        let failure = anonymous(serve(router).await)
            .catalog(None, 2)
            .await
            .unwrap_err();
        assert_eq!(failure.code, FailureCode::InvalidResponse, "{link}");
    }
}

#[tokio::test]
async fn a_full_page_without_link_continues_from_its_last_name() {
    let router = Router::new().route(
        "/v2/_catalog",
        get(|query: Params| async move {
            let n: usize = param(&query, "n").unwrap().parse().unwrap();
            let last = param(&query, "last").unwrap_or_default();
            let names: Vec<&str> = ["a", "b", "c", "d", "e"]
                .into_iter()
                .filter(|name| *name > last.as_str())
                .take(n)
                .collect();
            Json(json!({"repositories": names}))
        }),
    );
    let mut registry = anonymous(serve(router).await);
    assert_eq!(
        pages(&mut registry, 2).await.unwrap(),
        [vec!["a", "b"], vec!["c", "d"], vec!["e"]]
    );
}

/// A Bearer registry whose token service grants a token, then answers the catalog with `catalog`.
async fn token_registry(catalog: (StatusCode, &'static str)) -> Url {
    let router = Router::new()
        .route(
            "/token",
            get(|| async { Json(json!({"token": "granted"})) }),
        )
        .route(
            "/v2/_catalog",
            get(move |headers: HeaderMap| async move {
                if headers.get(header::AUTHORIZATION).is_none() {
                    let host = headers[header::HOST].to_str().unwrap();
                    let challenge = format!(r#"Bearer realm="http://{host}/token""#);
                    return (
                        StatusCode::UNAUTHORIZED,
                        [(header::WWW_AUTHENTICATE, challenge)],
                    )
                        .into_response();
                }
                assert_eq!(headers[header::AUTHORIZATION], "Bearer granted");
                (catalog.0, catalog.1).into_response()
            }),
        )
        .route("/v2/", get(|| async { Json(json!({})) }));
    serve(router).await
}

#[tokio::test]
async fn a_granted_token_that_is_refused_or_unsupported_means_no_catalog() {
    let unsupported = r#"{"errors":[{"code":"UNSUPPORTED","message":"not supported"}]}"#;
    for answer in [
        (StatusCode::FORBIDDEN, "denied"),
        (StatusCode::UNAUTHORIZED, "denied"),
        (StatusCode::BAD_REQUEST, unsupported),
    ] {
        let url = token_registry(answer).await;
        let target = target(&url, DiscoveryMode::Catalog, None, &[]);
        let mut session = Session::open(&target, &Credentials::default(), &endpoints(&url))
            .await
            .unwrap();
        let result = session.test(&target).await;
        assert_eq!(result.code, Some(FailureCode::NoCatalog), "{answer:?}");
        assert_eq!(
            result.suggested_mode,
            Some(DiscoveryMode::RepositoryList),
            "{answer:?}"
        );
    }
}

#[tokio::test]
async fn an_anonymous_caller_refused_the_catalog_scope_gets_no_catalog() {
    // GHCR answers the anonymous catalog-scope token request with 403 (dev check, 2026-12-05).
    let router = Router::new()
        .route("/token", get(|| async { StatusCode::FORBIDDEN }))
        .route(
            "/v2/_catalog",
            get(|headers: HeaderMap| async move {
                let host = headers[header::HOST].to_str().unwrap();
                let challenge = format!(r#"Bearer realm="http://{host}/token""#);
                (
                    StatusCode::UNAUTHORIZED,
                    [(header::WWW_AUTHENTICATE, challenge)],
                )
            }),
        );
    let failure = anonymous(serve(router).await)
        .catalog(None, 2)
        .await
        .unwrap_err();
    assert_eq!(failure.code, FailureCode::NoCatalog, "{}", failure.message);
}

#[tokio::test]
async fn a_basic_registry_without_its_catalog_means_no_catalog() {
    for status in [
        StatusCode::FORBIDDEN,
        StatusCode::METHOD_NOT_ALLOWED,
        StatusCode::NOT_IMPLEMENTED,
    ] {
        let router = Router::new().route(
            "/v2/_catalog",
            get(move |headers: HeaderMap| async move {
                let response: Response = if headers.get(header::AUTHORIZATION).is_none() {
                    (
                        StatusCode::UNAUTHORIZED,
                        [(header::WWW_AUTHENTICATE, r#"Basic realm="stub""#)],
                    )
                        .into_response()
                } else {
                    status.into_response()
                };
                response
            }),
        );
        let auth = RegistryAuth::Basic("reader".to_owned(), "secret".to_owned());
        let mut registry =
            Registry::new(serve(router).await, auth, reqwest::Client::new()).unwrap();
        let failure = registry.catalog(None, 1).await.unwrap_err();
        assert_eq!(failure.code, FailureCode::NoCatalog, "{status}");
    }
}

#[tokio::test]
async fn an_https_registry_sends_no_credentials_to_an_http_realm() {
    let auth = RegistryAuth::Basic("reader".to_owned(), "secret".to_owned());
    let base = Url::parse("https://registry.invalid").unwrap();
    let registry = Registry::new(base, auth, reqwest::Client::new()).unwrap();
    // The closed port proves that the refusal comes before any request.
    let failure = registry
        .catalog_token_from("http://127.0.0.1:9/token", None)
        .await
        .unwrap_err();
    assert_eq!(failure.code, FailureCode::InvalidResponse);
}

#[test]
fn challenges_and_links_parse() {
    assert_eq!(
        Challenge::parse(
            r#"Bearer realm="https://auth.example/token",service="registry.example",scope="x""#
        ),
        Challenge::Bearer {
            realm: "https://auth.example/token".to_owned(),
            service: Some("registry.example".to_owned())
        }
    );
    assert_eq!(
        Challenge::parse(r#"Basic realm="registry""#),
        Challenge::Other
    );
    assert_eq!(
        next_link(r#"</v2/_catalog?last=team%2Fx&n=2>; rel="next""#),
        Ok(Some("/v2/_catalog?last=team%2Fx&n=2".to_owned()))
    );
    assert_eq!(
        next_link(r#"<https://cdn.example/v2/_catalog?p=2>; rel=next, </v2/x>; rel="prev""#),
        Ok(Some("/v2/_catalog?p=2".to_owned()))
    );
    assert_eq!(next_link(r#"</v2/_catalog?p=0>; rel="prev""#), Ok(None));
}

#[tokio::test]
async fn catalog_pages_by_link_and_last() {
    let base = start(Some(CATALOG.to_vec()), true).await;
    let auth = RegistryAuth::Basic("reader".to_owned(), PASSWORD.to_owned());
    let mut registry = Registry::new(base.clone(), auth, reqwest::Client::new()).unwrap();
    let mut pages = Vec::new();
    let mut last: Option<String> = None;
    loop {
        let page = registry.catalog(last.as_deref(), 2).await.unwrap();
        pages.push(page.repositories);
        match page.next {
            Some(next) => last = Some(next),
            None => break,
        }
    }
    // The last page is full and has no Link, so one empty page more ends the catalog.
    let empty: Vec<&str> = Vec::new();
    assert_eq!(
        pages,
        [
            vec!["a", "b"],
            vec!["c", "team/x"],
            vec!["team/y", "z"],
            empty
        ]
    );

    let wrong = RegistryAuth::Basic("reader".to_owned(), "wrong".to_owned());
    let mut refused = Registry::new(base, wrong, reqwest::Client::new()).unwrap();
    let failure = refused.catalog(None, 2).await.unwrap_err();
    assert_eq!(failure.code, FailureCode::Unauthorized);
}

#[tokio::test]
async fn missing_catalog_names_the_mode_to_use() {
    let base = start(None, false).await;
    let endpoints = endpoints(&base);
    let generic = target(&base, DiscoveryMode::Catalog, None, &[]);
    let mut session = Session::open(&generic, &Credentials::default(), &endpoints)
        .await
        .unwrap();
    let result = session.test(&generic).await;
    assert!(!result.ok && !result.catalog);
    assert_eq!(result.code, Some(FailureCode::NoCatalog));
    assert_eq!(result.suggested_mode, Some(DiscoveryMode::RepositoryList));

    let hub = Url::parse("https://docker.io/acme").unwrap();
    let provider = ProviderTarget::detect(&hub);
    let known = target(&hub, DiscoveryMode::Catalog, provider, &[]);
    let mut session = Session::open(&known, &Credentials::default(), &endpoints)
        .await
        .unwrap();
    let result = session.test(&known).await;
    assert_eq!(result.code, Some(FailureCode::NoCatalog));
    assert_eq!(result.suggested_mode, Some(DiscoveryMode::Provider));

    let listed = target(&base, DiscoveryMode::RepositoryList, None, &["team/app"]);
    let mut session = Session::open(&listed, &Credentials::default(), &endpoints)
        .await
        .unwrap();
    assert!(session.test(&listed).await.ok, "a name needs no catalog");
    let missing = target(&base, DiscoveryMode::RepositoryList, None, &["team/gone"]);
    let result = session.test(&missing).await;
    assert_eq!(result.code, Some(FailureCode::NotFound));
}
