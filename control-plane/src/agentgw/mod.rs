//! Agent gateway capability: clusters, single-use enrollment tokens, the built-in CA and the mTLS
//! agent port where agents enrol and renew (Story 3.1) and report their running containers
//! (Story 3.2). Agents always connect; this never dials out.

mod api;
mod authority;
mod enrol;
mod listener;
mod report;
mod running;
mod store;
mod token;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::OnceCell;

use crate::keyring::MasterKeys;
use authority::Authority;
pub use listener::AgentPort;

const LISTEN_ADDR: &str = "ARMOURY_AGENT_LISTEN_ADDR";
const CERTIFICATE_LIFETIME: &str = "ARMOURY_AGENT_CERTIFICATE_LIFETIME";
const TOKEN_LIFETIME: &str = "ARMOURY_AGENT_TOKEN_LIFETIME";
const HOUR: Duration = Duration::from_secs(60 * 60);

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
    #[error("the operating system gave no randomness")]
    Random,
    #[error("the agent port: {0}")]
    Io(#[from] std::io::Error),
}

/// The settings of the agent port (Helm values `control-plane.agentPort.*`).
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub listen: SocketAddr,
    pub certificate_lifetime: Duration,
    pub token_lifetime: Duration,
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
        Ok(Self {
            listen,
            certificate_lifetime,
            token_lifetime,
        })
    }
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
}

impl Gateway {
    pub fn new(pool: PgPool, keys: MasterKeys, config: Config) -> Self {
        Self {
            pool,
            keys,
            config,
            authority: Arc::new(OnceCell::new()),
        }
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
}
