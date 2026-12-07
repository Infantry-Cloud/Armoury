//! Provider tests against stub APIs: detection, token exchange and listing across pages.

use std::sync::{Arc, Mutex};

use aws_lc_rs::{encoding::AsDer, rsa::KeySize, signature::RsaKeyPair};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::HeaderMap,
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use super::*;
use crate::inventory::stub_server::{endpoints, serve};

/// Every page of a provider, following `next`.
async fn every_page(session: &ProviderSession, endpoints: &Endpoints) -> Vec<Vec<String>> {
    let mut pages = Vec::new();
    let mut token: Option<String> = None;
    loop {
        let page = session.list(endpoints, token.as_deref()).await.unwrap();
        pages.push(page.repositories);
        match page.next {
            Some(next) => token = Some(next),
            None => return pages,
        }
    }
}

#[test]
fn the_url_host_names_the_provider() {
    let detect = |url: &str| ProviderTarget::detect(&Url::parse(url).unwrap());
    assert_eq!(
        detect("https://123456789012.dkr.ecr.eu-west-1.amazonaws.com"),
        Some(ProviderTarget::Ecr {
            registry_id: "123456789012".to_owned(),
            region: "eu-west-1".to_owned()
        })
    );
    assert_eq!(
        detect("https://europe-docker.pkg.dev/acme/images/"),
        Some(ProviderTarget::ArtifactRegistry {
            location: "europe".to_owned(),
            project: "acme".to_owned(),
            repository: "images".to_owned()
        })
    );
    assert_eq!(
        detect("https://docker.io/library"),
        Some(ProviderTarget::DockerHub {
            namespace: "library".to_owned()
        })
    );
    for other in [
        "https://ghcr.io",
        "https://docker.io",
        "https://europe-docker.pkg.dev/acme",
        "https://12345.dkr.ecr.eu-west-1.amazonaws.com",
        "https://s3.amazonaws.com",
    ] {
        assert_eq!(detect(other), None, "{other}");
    }
}

#[test]
fn sigv4_signs_as_an_independent_implementation_does() {
    // Computed with Python's hmac and hashlib from the same canonical request.
    let authorization = ecr::signature_for_test(
        "test-secret",
        "20261205T040940Z",
        r#"{"maxResults":100,"registryId":"123456789012"}"#,
    );
    assert_eq!(
        authorization,
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261205/us-east-1/ecr/aws4_request, \
         SignedHeaders=content-type;host;x-amz-date;x-amz-target, \
         Signature=529a430cee12dda24de81c73a382b19c2cbe3c92368df2aede6387448802d108"
    );
}

#[tokio::test]
async fn ecr_lists_repositories_across_pages() {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let calls = Arc::clone(&seen);
    let router = Router::new().route(
        "/",
        post(move |headers: HeaderMap, body: String| {
            let calls = Arc::clone(&calls);
            async move {
                let body: Value = serde_json::from_str(&body).unwrap();
                let header = |name: &str| headers[name].to_str().unwrap().to_owned();
                assert_eq!(header("content-type"), "application/x-amz-json-1.1");
                assert!(header("authorization").starts_with("AWS4-HMAC-SHA256 Credential=reader/"));
                let target = header("x-amz-target");
                calls.lock().unwrap().push(target.clone());
                if target.ends_with("GetAuthorizationToken") {
                    let token = STANDARD.encode("AWS:registry-password");
                    return Json(json!({"authorizationData": [{"authorizationToken": token}]}));
                }
                assert_eq!(body["registryId"], "123456789012");
                Json(match body["nextToken"].as_str() {
                    None => json!({"repositories": [{"repositoryName": "a"}, {"repositoryName": "team/b"}], "nextToken": "t2"}),
                    Some("t2") => json!({"repositories": [{"repositoryName": "c"}]}),
                    Some(other) => panic!("unknown token {other}"),
                })
            }
        }),
    );
    let endpoints = endpoints(&serve(router).await);
    let target = ProviderTarget::Ecr {
        registry_id: "123456789012".to_owned(),
        region: "eu-west-1".to_owned(),
    };
    let credentials = Credentials {
        access_key_id: Some("reader".to_owned()),
        secret_access_key: Some("key".to_owned()),
        ..Credentials::default()
    };
    let (session, auth) = ProviderSession::open(&target, &credentials, &endpoints)
        .await
        .unwrap();
    assert_eq!(
        auth,
        RegistryAuth::Basic("AWS".to_owned(), "registry-password".to_owned())
    );
    assert_eq!(
        every_page(&session, &endpoints).await,
        [vec!["a", "team/b"], vec!["c"]]
    );
    assert_eq!(seen.lock().unwrap().len(), 3);
}

/// A service-account key file with a freshly generated RSA key.
fn service_account_key() -> String {
    let pair = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
    let der = AsDer::<aws_lc_rs::encoding::Pkcs8V1Der>::as_der(&pair).unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    json!({"client_email": "reader@acme.iam.gserviceaccount.com", "private_key": pem}).to_string()
}

#[tokio::test]
async fn artifact_registry_lists_repositories_across_pages() {
    let router = Router::new()
        .route(
            "/token",
            post(|body: String| async move {
                assert!(body.contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer"));
                assert!(body.contains("assertion="));
                Json(json!({"access_token": "access"}))
            }),
        )
        .route(
            "/v1/projects/acme/locations/europe/repositories/images/packages",
            get(|headers: HeaderMap, Query(query): Query<Vec<(String, String)>>| async move {
                assert_eq!(headers["authorization"], "Bearer access");
                let token = query.iter().find(|(key, _)| key == "pageToken");
                let name = |image: &str| {
                    format!("projects/acme/locations/europe/repositories/images/packages/{image}")
                };
                Json(match token.map(|(_, value)| value.as_str()) {
                    None => json!({"packages": [{"name": name("app")}, {"name": name("team%2Fapi")}], "nextPageToken": "p2"}),
                    Some("p2") => json!({"packages": [{"name": name("web")}]}),
                    Some(other) => panic!("unknown token {other}"),
                })
            }),
        );
    let endpoints = endpoints(&serve(router).await);
    let target = ProviderTarget::ArtifactRegistry {
        location: "europe".to_owned(),
        project: "acme".to_owned(),
        repository: "images".to_owned(),
    };
    let credentials = Credentials {
        service_account_key: Some(service_account_key()),
        ..Credentials::default()
    };
    let (session, auth) = ProviderSession::open(&target, &credentials, &endpoints)
        .await
        .unwrap();
    assert_eq!(
        auth,
        RegistryAuth::Basic("oauth2accesstoken".to_owned(), "access".to_owned())
    );
    assert_eq!(
        every_page(&session, &endpoints).await,
        [
            vec!["acme/images/app", "acme/images/team/api"],
            vec!["acme/images/web"]
        ]
    );
}

#[test]
fn the_jwt_grant_is_signed_rs256_for_the_token_endpoint() {
    let assertion =
        artifact_registry::assertion_for_test(&service_account_key(), "https://token.example")
            .unwrap();
    let parts: Vec<&str> = assertion.split('.').collect();
    assert_eq!(parts.len(), 3);
    let decode = |part: &str| -> Value {
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(part)
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    };
    assert_eq!(decode(parts[0])["alg"], "RS256");
    let claims = decode(parts[1]);
    assert_eq!(claims["aud"], "https://token.example");
    assert_eq!(claims["iss"], "reader@acme.iam.gserviceaccount.com");
    assert!(artifact_registry::assertion_for_test("{}", "https://token.example").is_err());
}

#[tokio::test]
async fn docker_hub_lists_repositories_across_pages() {
    let router = Router::new()
        .route(
            "/v2/auth/token",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body, json!({"identifier": "reader", "secret": "token"}));
                Json(json!({"access_token": "hub"}))
            }),
        )
        .route(
            "/v2/namespaces/{namespace}/repositories",
            get(
                |Path(namespace): Path<String>, headers: HeaderMap, Query(query): Query<Vec<(String, String)>>| async move {
                    assert_eq!(namespace, "acme");
                    assert_eq!(headers["authorization"], "Bearer hub");
                    let page = query.iter().find(|(key, _)| key == "page").map(|(_, value)| value.clone());
                    Json(match page.as_deref() {
                        Some("1") => json!({"results": [{"name": "app"}], "next": "https://hub/v2/...&page=2"}),
                        Some("2") => json!({"results": [{"name": "web"}], "next": null}),
                        other => panic!("unknown page {other:?}"),
                    })
                },
            ),
        );
    let endpoints = endpoints(&serve(router).await);
    let target = ProviderTarget::DockerHub {
        namespace: "acme".to_owned(),
    };
    let credentials = Credentials {
        username: Some("reader".to_owned()),
        password: Some("token".to_owned()),
        ..Credentials::default()
    };
    let (session, auth) = ProviderSession::open(&target, &credentials, &endpoints)
        .await
        .unwrap();
    assert_eq!(
        auth,
        RegistryAuth::Basic("reader".to_owned(), "token".to_owned())
    );
    assert_eq!(
        every_page(&session, &endpoints).await,
        [vec!["acme/app"], vec!["acme/web"]]
    );
}

#[tokio::test]
async fn a_refused_token_exchange_is_unauthorized() {
    let router = Router::new().route(
        "/v2/auth/token",
        post(|| async { (axum::http::StatusCode::UNAUTHORIZED, "bad credentials") }),
    );
    let endpoints = endpoints(&serve(router).await);
    let target = ProviderTarget::DockerHub {
        namespace: "acme".to_owned(),
    };
    let credentials = Credentials {
        username: Some("reader".to_owned()),
        password: Some("wrong".to_owned()),
        ..Credentials::default()
    };
    let Err(failure) = ProviderSession::open(&target, &credentials, &endpoints).await else {
        panic!("the exchange must fail");
    };
    assert_eq!(failure.code, FailureCode::Unauthorized);
}

#[tokio::test]
async fn ecr_and_google_refusals_with_400_are_unauthorized() {
    let router = Router::new()
        .route(
            "/",
            post(|| async {
                let body = json!({"__type": "UnrecognizedClientException", "message": "The security token included in the request is invalid."});
                (axum::http::StatusCode::BAD_REQUEST, Json(body))
            }),
        )
        .route(
            "/token",
            post(|| async {
                let body = json!({"error": "invalid_grant", "error_description": "Invalid JWT Signature."});
                (axum::http::StatusCode::BAD_REQUEST, Json(body))
            }),
        );
    let endpoints = endpoints(&serve(router).await);
    let ecr = ProviderTarget::Ecr {
        registry_id: "123456789012".to_owned(),
        region: "eu-west-1".to_owned(),
    };
    let keys = Credentials {
        access_key_id: Some("reader".to_owned()),
        secret_access_key: Some("wrong".to_owned()),
        ..Credentials::default()
    };
    let google = ProviderTarget::ArtifactRegistry {
        location: "europe".to_owned(),
        project: "acme".to_owned(),
        repository: "images".to_owned(),
    };
    let key = Credentials {
        service_account_key: Some(service_account_key()),
        ..Credentials::default()
    };
    for (target, credentials) in [(ecr, keys), (google, key)] {
        let Err(failure) = ProviderSession::open(&target, &credentials, &endpoints).await else {
            panic!("{target:?}: the exchange must fail");
        };
        assert_eq!(
            failure.code,
            FailureCode::Unauthorized,
            "{target:?}: {failure:?}"
        );
    }
    assert_eq!(
        status_failure(
            "ECR",
            StatusCode::BAD_REQUEST,
            r#"{"__type":"ValidationException"}"#
        )
        .code,
        FailureCode::ProviderError,
        "another 400 stays a provider error"
    );
    assert_eq!(
        status_failure("the feed", StatusCode::GONE, "gone").code,
        FailureCode::NotFound,
        "a Go proxy's 410 is not found"
    );
}
