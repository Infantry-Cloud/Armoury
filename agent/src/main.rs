//! Cluster-agent entrypoint: wiring only. Workload watchers and the reporter arrive with Story 3.2.

mod identity;

use anyhow::Context;
use k8s_openapi::apimachinery::pkg::version::Info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    // NOTE: the kube client takes the process default crypto provider, so it is set once first.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let client = kube::Client::try_default()
        .await
        .context("loading the in-cluster Kubernetes config")?;
    let cluster: Info = client
        .apiserver_version()
        .await
        .context("reading the Kubernetes API version")?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), kubernetes = %cluster.git_version, "armoury-agent started");

    let settings = identity::Settings::from_env();
    let store = identity::Store::new(client, settings.secret.clone());
    // The identity task ends only when it needs an admin; the agent then waits without an error.
    let identity = tokio::spawn(async move {
        if let Err(error) = identity::run(settings, store).await {
            tracing::error!(%error, "the agent identity stopped; restart the agent to try again");
        }
    });

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        _ = terminate.recv() => {}
    }
    identity.abort();
    Ok(())
}
