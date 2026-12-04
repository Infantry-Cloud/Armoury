//! Control-plane entrypoint: wiring only (configuration, logging, `serve` or `migrate`).

mod auth;
mod blob;
mod health;
mod httpapi;
mod instance;
mod postgres;
mod preferences;

use std::{
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, Instant},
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

    let database = postgres::Config::from_env().context("database settings")?;
    let store = blob::Store::new(blob::Config::from_env().context("object store settings")?)
        .context("object store client")?;
    match std::env::args().nth(1).as_deref() {
        None | Some("serve") => serve(&database, store).await,
        Some("migrate") => migrate(&database, &store).await,
        Some(other) => bail!("unknown command {other:?}; use `armoury` or `armoury migrate`"),
    }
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
    let api = httpapi::Api {
        readiness: health::Readiness::new(
            pool.clone(),
            store,
            format!("{}:{}", database.host, database.port),
            postgres::compiled_schema_version(),
        ),
        air_gapped: instance::air_gapped_from_env()?,
        auth: auth::Auth::new(auth_config, pool.clone()).context("OIDC client")?,
        preferences: preferences::Store::new(pool),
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
