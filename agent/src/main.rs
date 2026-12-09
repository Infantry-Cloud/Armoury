//! Cluster-agent entrypoint: wiring only. The identity, the cluster reads and the report stream run
//! as three tasks that share the identity and the running set over `watch` channels.

mod identity;
mod report;
mod watch;

use anyhow::Context;
use k8s_openapi::apimachinery::pkg::version::Info;
use tracing_subscriber::EnvFilter;

/// Set in namespace scope (`agent.watch.scope=namespace`): the agent reads only this namespace.
const WATCH_NAMESPACE: &str = "ARMOURY_WATCH_NAMESPACE";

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
    let store = identity::Store::new(client.clone(), settings.secret.clone());
    let watch_namespace = std::env::var(WATCH_NAMESPACE)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    tracing::info!(namespace = ?watch_namespace, "watching running pods");
    let (identity_sender, identity_receiver) = tokio::sync::watch::channel(None);
    let (running_sender, running_receiver) = tokio::sync::watch::channel(None);
    let mut tasks = vec![tokio::spawn(watch::run(
        client,
        watch_namespace,
        running_sender,
    ))];
    if let Some(address) = settings.address.clone() {
        tasks.push(tokio::spawn(report::run(
            address,
            identity_receiver,
            running_receiver,
        )));
    }
    // The identity task ends only when it needs an admin; the agent then waits without an error.
    tasks.push(tokio::spawn(identity::run(
        settings,
        store,
        identity_sender,
    )));

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        _ = terminate.recv() => {}
    }
    for task in tasks {
        task.abort();
    }
    Ok(())
}
