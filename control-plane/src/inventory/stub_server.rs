//! Test stub servers: an axum router on a loopback port, for the registry and provider unit tests.

use reqwest::Url;

use super::Endpoints;

/// Serves `router` until the test ends and gives its base URL.
pub async fn serve(router: axum::Router) -> Url {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Url::parse(&format!("http://{addr}")).unwrap()
}

/// Every provider API and the provider registry at `base`.
pub fn endpoints(base: &Url) -> Endpoints {
    let mut token = base.clone();
    token.set_path("/token");
    Endpoints {
        http: reqwest::Client::new(),
        ecr: Some(base.clone()),
        artifact_registry: base.clone(),
        google_token: token,
        docker_hub: base.clone(),
        provider_registry: Some(base.clone()),
    }
}
