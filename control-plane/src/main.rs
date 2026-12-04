//! Control-plane entrypoint: wiring only (configuration, logging and the commands).

mod auth;
mod blob;
mod evidence;
mod health;
mod httpapi;
mod instance;
mod postgres;
mod preferences;

use std::{
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, bail};
use tracing_subscriber::EnvFilter;

/// UI and API share one origin on this address unless `ARMOURY_LISTEN_ADDR` says otherwise.
const DEFAULT_LISTEN_ADDR: &str = "0.0.0.0:8080";
/// Where the control-plane image puts the web app build.
const DEFAULT_WEB_ROOT: &str = "/usr/share/armoury/web";
/// How long `armoury migrate` waits for the database to answer.
const DEFAULT_MIGRATE_TIMEOUT: Duration = Duration::from_secs(600);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    // NOTE: rustls has two crypto providers in this binary (aws-lc-rs and ring); the kube client
    // takes the process default, so it must be set once before any client is built.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let database = || postgres::Config::from_env().context("database settings");
    let store = || -> anyhow::Result<blob::Store> {
        blob::Store::new(blob::Config::from_env().context("object store settings")?)
            .context("object store client")
    };
    match std::env::args().nth(1).as_deref() {
        None | Some("serve") => serve(&database()?, store()?).await,
        Some("migrate") => migrate(&database()?, &store()?).await,
        Some("maintain") => maintain(&database()?).await,
        Some("store-check") => store_check(&store()?).await,
        Some(other) => bail!(
            "unknown command {other:?}; use `armoury`, `armoury migrate`, `armoury maintain` or `armoury store-check`"
        ),
    }
}

/// The daily maintenance CronJob, as the owner login: month partitions 3 months ahead.
async fn maintain(database: &postgres::Config) -> anyhow::Result<()> {
    tracing::info!(host = %database.host, port = database.port, "maintaining the database");
    let created = postgres::maintain(database).await?;
    tracing::info!(created, "maintenance finished");
    Ok(())
}

/// Writes one content-addressed object and reads it back: proves S3 write and read access.
async fn store_check(store: &blob::Store) -> anyhow::Result<()> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let content = format!("armoury store-check {} {nanos}\n", std::process::id());
    let key = store.put_content(content.clone().into_bytes()).await?;
    let read = store.get_content(&key).await?;
    if read != content.as_bytes() {
        bail!("the object {key} holds other content than was written");
    }
    tracing::info!(key, bucket = store.bucket_name(), "store check passed");
    Ok(())
}

/// River, then sqlx migrations and grants (as the owner login), then the bucket.
async fn migrate(database: &postgres::Config, store: &blob::Store) -> anyhow::Result<()> {
    let timeout = match std::env::var("ARMOURY_MIGRATE_TIMEOUT") {
        Ok(value) => postgres::parse_timeout(&value)
            .with_context(|| format!("ARMOURY_MIGRATE_TIMEOUT {value:?} is not like 30s or 10m"))?,
        Err(_) => DEFAULT_MIGRATE_TIMEOUT,
    };
    tracing::info!(host = %database.host, port = database.port, ?timeout, "migrating the database");
    let deadline = Instant::now() + timeout;
    let version = postgres::migrate(database, timeout).await?;
    let created = store.ensure_bucket_until(deadline).await?;
    tracing::info!(
        version,
        bucket = store.bucket_name(),
        created,
        "migration finished"
    );
    Ok(())
}

async fn serve(database: &postgres::Config, store: blob::Store) -> anyhow::Result<()> {
    let listen: SocketAddr = std::env::var("ARMOURY_LISTEN_ADDR")
        .unwrap_or_else(|_| DEFAULT_LISTEN_ADDR.to_owned())
        .parse()
        .context("ARMOURY_LISTEN_ADDR")?;
    let web_root = std::env::var_os("ARMOURY_WEB_ROOT")
        .map_or_else(|| PathBuf::from(DEFAULT_WEB_ROOT), PathBuf::from);
    let auth_config =
        auth::Config::from_env().context("bootstrap admin, sign-in and OIDC settings")?;
    let pool = database.lazy_pool();
    let storage = health::StorageConfig::from_env().context("storage health settings")?;
    let capacity = match (storage.volume_claim, storage.budget) {
        (Some(claim), _) => health::Capacity::Volume {
            claim,
            client: kube_client().await,
        },
        (None, Some(budget)) => health::Capacity::Budget(budget),
        (None, None) => health::Capacity::Unknown,
    };
    let api = httpapi::Api {
        readiness: health::Readiness::new(
            pool.clone(),
            store,
            format!("{}:{}", database.host, database.port),
            postgres::compiled_schema_version(),
        ),
        air_gapped: instance::air_gapped_from_env()?,
        auth: auth::Auth::new(auth_config, pool.clone()).context("OIDC client")?,
        preferences: preferences::Store::new(pool.clone()),
        ledger: evidence::Ledger::new(pool.clone()),
        storage: health::Storage::new(pool, capacity, storage.warn_percent),
    };
    let policies = auth::rbac::Policies::generated().context("RBAC policy table")?;
    // TODO(Story 9.5): read the first `x-armoury-role-setting` from the settings.
    let role_settings = auth::rbac::RoleSettings::default();

    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .with_context(|| format!("binding {listen}"))?;
    tracing::info!(addr = %listen, web_root = %web_root.display(), air_gapped = api.air_gapped, "control plane listening");
    let app = httpapi::router(&web_root, api, policies, role_settings)
        .into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("serving HTTP")
}

/// The Kubernetes client that reads the database volume claim; none when no configuration exists
/// (the storage health then reports the volume size as not readable).
async fn kube_client() -> Option<kube::Client> {
    match kube::Client::try_default().await {
        Ok(client) => Some(client),
        Err(error) => {
            tracing::warn!(%error, "no Kubernetes client: the database volume size is not readable");
            None
        }
    }
}

/// Resolves on Ctrl-C or SIGTERM, so Kubernetes can stop the Pod cleanly.
async fn shutdown_signal() {
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "SIGTERM handler unavailable");
                std::future::pending::<()>().await;
            }
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = terminate => {}
    }
}
