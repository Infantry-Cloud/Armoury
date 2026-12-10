//! Agent gateway capability: clusters, single-use enrollment tokens, the built-in CA and the mTLS
//! agent port where agents enrol and renew (Story 3.1) and report their running containers
//! (Story 3.2); each cluster's connection state from its last heartbeat (Story 3.3); the HTTPS
//! long-poll fallback and an operator's server certificate (Story 3.4). Agents always connect; this
//! never dials out.

mod api;
mod authority;
mod enrol;
mod listener;
mod poll;
mod report;
mod running;
mod store;
mod token;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::{OnceCell, Semaphore};

use crate::keyring::MasterKeys;
use authority::Authority;
pub use listener::AgentPort;
use listener::OperatorChain;
pub(crate) use store::Cluster;

const LISTEN_ADDR: &str = "ARMOURY_AGENT_LISTEN_ADDR";
const CERTIFICATE_LIFETIME: &str = "ARMOURY_AGENT_CERTIFICATE_LIFETIME";
const TOKEN_LIFETIME: &str = "ARMOURY_AGENT_TOKEN_LIFETIME";
const STALE_AFTER: &str = "ARMOURY_AGENT_STALE_AFTER";
const DISCONNECTED_AFTER: &str = "ARMOURY_AGENT_DISCONNECTED_AFTER";
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// ponytail: a fixed bound, not a Helm value; two snapshots at a time leave most pool connections
/// to the REST API while ten agents reconnect (NFR3). Deltas and heartbeats are not bounded.
const SNAPSHOT_SLOTS: usize = 2;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{name} {value:?} is not valid: {rule}")]
    Setting {
        name: &'static str,
        value: String,
        rule: &'static str,
    },
    #[error("agent gateway store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the agent CA key: {0}")]
    Keyring(#[from] crate::keyring::Error),
    #[error("certificate: {0}")]
    Certificate(#[from] rcgen::Error),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[error("the stored agent CA certificate does not parse")]
    StoredCa,
    #[error("a certificate lifetime is out of range")]
    Validity,
    #[error("a running match {0:?} is not in the contract")]
    Match(String),
    #[error("the operating system gave no randomness")]
    Random,
    #[error("the agent port: {0}")]
    Io(#[from] std::io::Error),
}

/// The settings of the agent port (Helm values `control-plane.agentPort.*`).
#[derive(Clone, Debug)]
pub struct Config {
    pub listen: SocketAddr,
    pub certificate_lifetime: Duration,
    pub token_lifetime: Duration,
    /// A cluster whose last heartbeat is older reads `stale`, then `disconnected`.
    pub stale_after: Duration,
    pub disconnected_after: Duration,
    /// The server chain from `agentPort.tls.secretName`; `None` presents the built-in one.
    pub operator: Option<OperatorChain>,
}

/// An enrolled cluster's connection, from the age of its last heartbeat; never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Reporting,
    Stale,
    Disconnected,
}

impl Config {
    /// The connection after `quiet` since the last heartbeat; no heartbeat yet is `Disconnected`.
    pub fn connection(&self, quiet: Option<Duration>) -> Connection {
        match quiet {
            Some(quiet) if quiet < self.stale_after => Connection::Reporting,
            Some(quiet) if quiet < self.disconnected_after => Connection::Stale,
            _ => Connection::Disconnected,
        }
    }
}

impl Config {
    /// Unset values take the Helm defaults; a value out of its range refuses the start.
    pub fn from_env() -> Result<Self, Error> {
        let read = |name: &'static str, default: &str| {
            let value = std::env::var(name).ok().filter(|value| !value.is_empty());
            (name, value.unwrap_or_else(|| default.to_owned()))
        };
        let (name, value) = read(LISTEN_ADDR, "0.0.0.0:8443");
        let listen = value.parse().map_err(|_| Error::Setting {
            name,
            value: value.clone(),
            rule: "an address like 0.0.0.0:8443",
        })?;
        let (name, value) = read(CERTIFICATE_LIFETIME, "720h");
        let certificate_lifetime = lifetime(name, value, HOUR, 90 * 24 * HOUR, "from 1h to 2160h")?;
        let (name, value) = read(TOKEN_LIFETIME, "1h");
        let token_lifetime = lifetime(
            name,
            value,
            Duration::from_secs(1),
            24 * HOUR,
            "above 0s, at most 24h",
        )?;
        let (stale_after, disconnected_after) =
            thresholds(read(STALE_AFTER, "5m").1, read(DISCONNECTED_AFTER, "60m").1)?;
        // Read at the start, before the database: a bad pair refuses the start at once.
        // ponytail: a renewed Secret takes effect at the next restart; upgrade path: watch the files.
        let file = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        let operator =
            listener::operator_chain(file(listener::CERT_FILE), file(listener::KEY_FILE))?;
        Ok(Self {
            listen,
            certificate_lifetime,
            token_lifetime,
            stale_after,
            disconnected_after,
            operator,
        })
    }
}

/// Every cluster with its last heartbeat and its age by the database clock, in `sql`'s snapshot.
pub(crate) async fn clusters(sql: &mut sqlx::PgConnection) -> Result<Vec<Cluster>, Error> {
    store::list(sql).await
}

/// `staleAfter` from 1m to 24h, and `disconnectedAfter` above it, at most 720h.
fn thresholds(stale: String, disconnected: String) -> Result<(Duration, Duration), Error> {
    let stale_after = lifetime(STALE_AFTER, stale, MINUTE, 24 * HOUR, "from 1m to 24h")?;
    let disconnected_after = lifetime(
        DISCONNECTED_AFTER,
        disconnected,
        stale_after + Duration::from_secs(1),
        720 * HOUR,
        "above ARMOURY_AGENT_STALE_AFTER, at most 720h",
    )?;
    Ok((stale_after, disconnected_after))
}

fn lifetime(
    name: &'static str,
    value: String,
    least: Duration,
    most: Duration,
    rule: &'static str,
) -> Result<Duration, Error> {
    match crate::postgres::parse_timeout(&value) {
        Some(parsed) if (least..=most).contains(&parsed) => Ok(parsed),
        _ => Err(Error::Setting { name, value, rule }),
    }
}

/// The clusters and the agent CA; `main.rs` builds one and shares it with the REST API.
#[derive(Clone, Debug)]
pub struct Gateway {
    pool: PgPool,
    keys: MasterKeys,
    config: Config,
    /// Opened or made at the first use, so the start does not wait for the database.
    authority: Arc<OnceCell<Arc<Authority>>>,
    /// The slots that snapshot reconciliations take before a pool connection.
    snapshots: Arc<Semaphore>,
    streams: report::Streams,
}

impl Gateway {
    pub fn new(pool: PgPool, keys: MasterKeys, config: Config) -> Self {
        Self {
            pool,
            keys,
            config,
            authority: Arc::new(OnceCell::new()),
            snapshots: Arc::new(Semaphore::new(SNAPSHOT_SLOTS)),
            streams: report::Streams::default(),
        }
    }

    /// At shutdown: a snapshot that waits for a slot ends as `UNAVAILABLE`.
    fn close_snapshot_slots(&self) {
        self.snapshots.close();
    }

    async fn authority(&self) -> Result<Arc<Authority>, Error> {
        self.authority
            .get_or_try_init(|| async {
                Authority::load_or_create(&self.pool, &self.keys)
                    .await
                    .map(Arc::new)
            })
            .await
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifetimes_hold_to_their_ranges() {
        let certificate =
            |value: &str| lifetime("C", value.to_owned(), HOUR, 90 * 24 * HOUR, "").is_ok();
        assert!(certificate("1h") && certificate("720h") && certificate("2160h"));
        assert!(!certificate("59m") && !certificate("2161h") && !certificate("soon"));
    }

    #[test]
    fn the_connection_thresholds_hold_to_their_ranges() {
        let pair = |stale: &str, disconnected: &str| {
            thresholds(stale.to_owned(), disconnected.to_owned()).ok()
        };
        assert_eq!(pair("5m", "60m"), Some((5 * MINUTE, HOUR)), "the defaults");
        assert_eq!(
            pair("1m", "61s"),
            Some((MINUTE, MINUTE + Duration::from_secs(1)))
        );
        assert_eq!(pair("24h", "720h"), Some((24 * HOUR, 720 * HOUR)));
        for (stale, disconnected) in [("59s", "60m"), ("25h", "720h"), ("5m", "5m"), ("10m", "5m")]
        {
            assert_eq!(pair(stale, disconnected), None, "{stale} {disconnected}");
        }
        assert_eq!(pair("5m", "721h"), None);
    }

    #[test]
    fn the_connection_follows_the_age_of_the_last_heartbeat() {
        let config = Config {
            listen: ([127, 0, 0, 1], 0).into(),
            certificate_lifetime: HOUR,
            token_lifetime: HOUR,
            stale_after: 5 * MINUTE,
            disconnected_after: HOUR,
            operator: None,
        };
        let at = |quiet: Option<Duration>| config.connection(quiet);
        assert_eq!(at(Some(Duration::ZERO)), Connection::Reporting);
        assert_eq!(
            at(Some(5 * MINUTE - Duration::from_millis(1))),
            Connection::Reporting
        );
        assert_eq!(at(Some(5 * MINUTE)), Connection::Stale);
        assert_eq!(at(Some(HOUR - Duration::from_millis(1))), Connection::Stale);
        assert_eq!(at(Some(HOUR)), Connection::Disconnected);
        assert_eq!(at(None), Connection::Disconnected, "no heartbeat yet");
    }
}
