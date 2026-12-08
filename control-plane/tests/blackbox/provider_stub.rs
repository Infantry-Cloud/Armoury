//! A local stub of the provider APIs for a served control plane (DW-81): Amazon ECR
//! (`GetAuthorizationToken`, `DescribeRepositories`) and Google (the token endpoint and Artifact
//! Registry `packages.list`). It hands out one exchanged secret and checks no signature.
//! It is a test double, not an oracle: the assertions stay in the test files.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
};
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use super::{TestResult, feed_stub::serve};

struct Provider {
    /// The ECR registry password and the Google access token.
    exchanged: String,
    /// What the provider lists: ECR repository names, Artifact Registry image names.
    repositories: Vec<String>,
    /// `ecr <action>`, `google token` or `google packages`, one per answered call.
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Provider>>;

pub struct ProviderStub {
    addr: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Provider>) -> MutexGuard<'_, Provider> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ProviderStub {
    /// Starts the stub; every token exchange gives `exchanged`, every listing `repositories`.
    pub fn start(exchanged: &str, repositories: &[&str]) -> TestResult<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(Provider {
            exchanged: exchanged.to_owned(),
            repositories: repositories.iter().map(|name| (*name).to_owned()).collect(),
            calls: Vec::new(),
        }));
        let router = Router::new()
            .fallback(answer)
            .with_state(Arc::clone(&state));
        serve(listener, router)?;
        Ok(Self { addr, state })
    }

    /// The `serve` settings that send the provider calls here and every provider pull to `registry`.
    pub fn env(&self, registry: &str) -> Vec<(&'static str, Option<String>)> {
        let url = format!("http://{}", self.addr);
        vec![
            ("ARMOURY_TEST_ECR_URL", Some(url.clone())),
            ("ARMOURY_TEST_ARTIFACT_REGISTRY_URL", Some(url.clone())),
            (
                "ARMOURY_TEST_GOOGLE_TOKEN_URL",
                Some(format!("{url}/token")),
            ),
            (
                "ARMOURY_TEST_PROVIDER_REGISTRY_URL",
                Some(registry.to_owned()),
            ),
        ]
    }

    /// The ECR authorization token as the API gives it: base64 of `AWS:<registry password>`.
    pub fn ecr_token(&self) -> String {
        STANDARD.encode(format!("AWS:{}", lock(&self.state).exchanged))
    }

    /// Every answered call so far.
    pub fn calls(&self) -> Vec<String> {
        lock(&self.state).calls.clone()
    }
}

/// A Google service-account key file with a new RSA key and the key ID `id`; gives the file and
/// a part of the private key's base64 text, to search for.
pub fn service_account_key(id: &str) -> TestResult<(String, String)> {
    let pair = KeyPair::generate(KeySize::Rsa2048).map_err(|_| "RSA key generation failed")?;
    let der = AsDer::<Pkcs8V1Der>::as_der(&pair).map_err(|_| "no PKCS #8 form of the RSA key")?;
    let encoded = STANDARD.encode(der.as_ref());
    let part = encoded
        .get(200..264)
        .ok_or("the RSA key is shorter than expected")?
        .to_owned();
    let pem = format!("-----BEGIN PRIVATE KEY-----\n{encoded}\n-----END PRIVATE KEY-----\n");
    let key = json!({ "type": "service_account", "private_key_id": id, "private_key": pem,
        "client_email": "reader@acme.iam.gserviceaccount.com" });
    Ok((key.to_string(), part))
}

fn refused(status: StatusCode, code: &str) -> Response {
    (status, json!({ "__type": code, "error": code }).to_string()).into_response()
}

async fn answer(
    State(state): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> Response {
    let header = |name: &str| {
        let value = headers.get(name).and_then(|value| value.to_str().ok());
        value.unwrap_or_default().to_owned()
    };
    let (authorization, target) = (header("authorization"), header("x-amz-target"));
    let path = uri.path();
    let mut provider = lock(&state);
    let answer: Value = if path == "/" {
        // ECR: a signed JSON call whose action is the end of `X-Amz-Target`.
        if !authorization.starts_with("AWS4-HMAC-SHA256 Credential=") {
            return refused(StatusCode::BAD_REQUEST, "UnrecognizedClientException");
        }
        let action = target.rsplit('.').next().unwrap_or_default().to_owned();
        provider.calls.push(format!("ecr {action}"));
        if action == "GetAuthorizationToken" {
            let token = STANDARD.encode(format!("AWS:{}", provider.exchanged));
            json!({ "authorizationData": [{ "authorizationToken": token }] })
        } else {
            let names = provider.repositories.iter();
            let listed: Vec<Value> = names
                .map(|name| json!({ "repositoryName": name }))
                .collect();
            json!({ "repositories": listed })
        }
    } else if path == "/token" {
        if !body.contains("grant-type%3Ajwt-bearer") || !body.contains("assertion=") {
            return refused(StatusCode::BAD_REQUEST, "invalid_grant");
        }
        provider.calls.push("google token".to_owned());
        json!({ "access_token": provider.exchanged })
    } else if path.starts_with("/v1/projects/") && path.ends_with("/packages") {
        if authorization != format!("Bearer {}", provider.exchanged) {
            return refused(StatusCode::UNAUTHORIZED, "UNAUTHENTICATED");
        }
        provider.calls.push("google packages".to_owned());
        let parent = path.trim_start_matches("/v1/");
        let names = provider.repositories.iter();
        let listed: Vec<Value> = names
            .map(|name| json!({ "name": format!("{parent}/{}", name.replace('/', "%2F")) }))
            .collect();
        json!({ "packages": listed })
    } else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [(header::CONTENT_TYPE, "application/json")],
        answer.to_string(),
    )
        .into_response()
}
