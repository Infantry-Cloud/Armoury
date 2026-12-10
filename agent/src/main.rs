//! Cluster-agent entrypoint: wiring only. The identity, the cluster reads and the report stream run
//! as three tasks that share the identity and the running set over `watch` channels.

mod identity;
mod report;
mod watch;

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
    // A setting that cannot work refuses the start before anything runs.
    let settings = identity::Settings::from_env().context("the agent settings (agent.*)")?;
    tracing::info!(transport = ?settings.transport, proxy = ?settings.egress.proxy, bundle = settings.egress.bundle.is_some(), "agent settings");

    let client = kube::Client::try_default()
        .await
        .context("loading the in-cluster Kubernetes config")?;
    let cluster: Info = client
        .apiserver_version()
        .await
        .context("reading the Kubernetes API version")?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), kubernetes = %cluster.git_version, "armoury-agent started");

    let store = identity::Store::new(client.clone(), settings.secret.clone());
    let (identity_sender, identity_receiver) = tokio::sync::watch::channel(None);
    let mut tasks = Vec::new();
    // Without an address nothing can report, so the agent does not list or watch the cluster.
    if let Some(address) = settings.address.clone() {
        let namespace = watch::namespace_from_env();
        tracing::info!(?namespace, "watching running pods");
        let (running_sender, running_receiver) = tokio::sync::watch::channel(None);
        // Each new report stream asks the watch task for a new pod list (Story 3.3).
        let (relist_sender, relist_receiver) = tokio::sync::mpsc::channel(1);
        tasks.push(tokio::spawn(watch::run(
            client,
            namespace,
            running_sender,
            relist_receiver,
        )));
        let dial = report::Dial {
            address,
            transport: settings.transport,
            egress: settings.egress.clone(),
        };
        tasks.push(tokio::spawn(report::run(
            dial,
            identity_receiver,
            running_receiver,
            relist_sender,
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
