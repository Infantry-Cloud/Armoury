//! The agent's mTLS identity (Story 3.1): it makes its own key, enrols with the single-use token,
//! keeps the identity in its one Secret and renews it at half the lifetime.

mod client;
mod secret;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agent_proto::v1::IdentityErrorCode;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rcgen::{CertificateParams, KeyPair};
use sha2::{Digest, Sha256};
use x509_parser::{prelude::FromDer, prelude::X509Certificate};

use client::Outcome;
pub use secret::Store;

const ADDRESS: &str = "ARMOURY_CONTROL_PLANE_ADDRESS";
const TOKEN: &str = "ARMOURY_ENROLLMENT_TOKEN";
const SECRET: &str = "ARMOURY_IDENTITY_SECRET";
const TOKEN_PREFIX: &str = "armoury-enroll-v1";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The retry rule of the control plane's connections (Story 2.2): 1 min, doubled, at most 1 h.
const FIRST_RETRY: Duration = Duration::from_secs(60);
const LONGEST_RETRY: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the control plane's certificate is not from the CA that the token names")]
    WrongServer,
    #[error("the control plane answered HTTP {0}")]
    Status(u16),
    #[error("the control plane: {0}")]
    Http(#[from] reqwest::Error),
    #[error("TLS: {0}")]
    Tls(#[from] rustls::Error),
    #[error("an answer does not decode: {0}")]
    Decode(#[from] prost::DecodeError),
    #[error("the key or CSR: {0}")]
    Key(#[from] rcgen::Error),
    #[error("the identity Secret: {0}")]
    Kube(#[from] kube::Error),
}

/// The settings from the agent's environment (Helm values `agent.*`).
#[derive(Clone)]
pub struct Settings {
    /// `host:port` of the agent port; `None` until the chart sets `agent.controlPlane.address`.
    pub address: Option<String>,
    token: Option<String>,
    pub secret: String,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("address", &self.address)
            .field("token", &self.token.as_ref().map(|_| "[set]"))
            .field("secret", &self.secret)
            .finish()
    }
}

impl Settings {
    pub fn from_env() -> Self {
        let read = |name| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            address: read(ADDRESS),
            token: read(TOKEN),
            secret: read(SECRET).unwrap_or_else(|| "armoury-agent-identity".to_owned()),
        }
    }
}

/// The agent's key and certificate and the CA, as stored; `Debug` never shows the key.
#[derive(Clone)]
pub struct Identity {
    pub key_der: Vec<u8>,
    pub certificate_der: Vec<u8>,
    pub ca_der: Vec<u8>,
    /// SHA-256 of the token that made it, in hex.
    pub token_sha256: Option<String>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Identity").finish_non_exhaustive()
    }
}

/// What the agent does at its start, from its stored identity and its token setting.
#[derive(Debug, PartialEq, Eq)]
enum Start<'t> {
    /// A token that did not make the stored identity: enrol with it.
    Enrol(&'t str),
    /// The stored identity, renewed when due.
    Keep,
    /// Nothing to work with until an admin sets a token.
    Wait,
}

fn start<'t>(stored: Option<&Identity>, token: Option<&'t str>) -> Start<'t> {
    let used = stored.and_then(|identity| identity.token_sha256.as_deref());
    match token {
        Some(token) if used != Some(token_sha256(token).as_str()) => Start::Enrol(token),
        _ if stored.is_some() => Start::Keep,
        _ => Start::Wait,
    }
}

/// Keeps the identity current, forever. Returns only when it cannot go on without an admin.
pub async fn run(settings: Settings, store: Store) {
    let Some(address) = settings.address.clone() else {
        tracing::info!(
            variable = ADDRESS,
            "no control-plane address is set (agent.controlPlane.address); the agent waits"
        );
        return;
    };
    let stored = load_until_done(&store).await;
    let mut identity = match (start(stored.as_ref(), settings.token.as_deref()), stored) {
        (Start::Enrol(token), stored) => match (enrol_until_done(&address, token).await, stored) {
            (Some(identity), _) => {
                // The token is consumed now, so a failed save must not lose the identity.
                save_until_done(&store, &identity).await;
                identity
            }
            // A refused new token leaves a working identity in use; renewal shows if it is revoked.
            (None, Some(identity)) => {
                tracing::info!("the agent keeps its stored identity");
                identity
            }
            (None, None) => return,
        },
        (Start::Keep, Some(identity)) => identity,
        (Start::Keep | Start::Wait, _) => {
            tracing::info!(
                variable = TOKEN,
                "no identity and no enrollment token (agent.enrollment.token); the agent waits"
            );
            return;
        }
    };
    loop {
        // The floor stops a hot loop when the agent's clock runs ahead of the control plane's.
        let wait = renewal_due(&identity.certificate_der, now())
            .unwrap_or_default()
            .max(FIRST_RETRY);
        tracing::info!(renew_in_s = wait.as_secs(), "agent identity ready");
        tokio::time::sleep(wait).await;
        let Some(renewed) = renew_until_done(&address, &identity).await else {
            return;
        };
        save_until_done(&store, &renewed).await;
        identity = renewed;
    }
}

/// Enrols with `token`; `None` after a refusal or a wrong server, which another try cannot fix.
async fn enrol_until_done(address: &str, token: &str) -> Option<Identity> {
    let Some(fingerprint) = token_fingerprint(token) else {
        tracing::error!(
            variable = TOKEN,
            "the enrollment token is not in the form armoury-enroll-v1.<random>.<fingerprint>; an admin issues a new one"
        );
        return None;
    };
    let mut failures = 0;
    loop {
        let attempt = async {
            let key = KeyPair::generate()?;
            let csr = CertificateParams::default()
                .serialize_request(&key)?
                .der()
                .to_vec();
            let outcome = client::enrol(address, fingerprint, token, csr).await?;
            Ok::<_, Error>((key, outcome))
        };
        match attempt.await {
            Ok((key, Outcome::Issued(issued))) => {
                tracing::info!(not_after = issued.not_after, "the agent enrolled");
                return Some(Identity {
                    key_der: key.serialize_der(),
                    certificate_der: issued.certificate_der,
                    ca_der: issued.ca_der,
                    token_sha256: Some(token_sha256(token)),
                });
            }
            Ok((_, Outcome::Refused(code))) => {
                tracing::error!(
                    code = code.as_str_name(),
                    "the control plane refused the enrollment token; an admin issues a new one"
                );
                return None;
            }
            Err(Error::WrongServer) => {
                tracing::error!(
                    address,
                    "the control plane's certificate is not from the CA that the token names; the token is not sent and not tried again"
                );
                return None;
            }
            Err(error) => {
                failures += 1;
                let wait = backoff(failures);
                tracing::warn!(%error, retry_in_s = wait.as_secs(), "enrolment failed; trying again");
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Renews with a new key; `None` when the control plane refuses the certificate (revoked).
async fn renew_until_done(address: &str, identity: &Identity) -> Option<Identity> {
    let mut failures = 0;
    loop {
        let attempt = async {
            let key = KeyPair::generate()?;
            let csr = CertificateParams::default()
                .serialize_request(&key)?
                .der()
                .to_vec();
            Ok::<_, Error>((key, client::renew(address, identity, csr).await?))
        };
        match attempt.await {
            Ok((key, Outcome::Issued(issued))) => {
                tracing::info!(
                    not_after = issued.not_after,
                    "the agent certificate was renewed"
                );
                return Some(Identity {
                    key_der: key.serialize_der(),
                    certificate_der: issued.certificate_der,
                    ca_der: issued.ca_der,
                    token_sha256: identity.token_sha256.clone(),
                });
            }
            Ok((_, Outcome::Refused(code))) => {
                let revoked = code == IdentityErrorCode::CertificateRefused;
                tracing::error!(
                    code = code.as_str_name(),
                    revoked,
                    "the control plane refused the agent certificate; an admin issues a new token"
                );
                return None;
            }
            Err(error) => {
                failures += 1;
                let wait = backoff(failures);
                // NOTE: the port ends a revoked, replaced or expired certificate's handshake, so it shows here.
                tracing::warn!(%error, retry_in_s = wait.as_secs(), "renewal failed: the control plane is unreachable or refused this certificate (revoked, enrolled again or expired); trying again");
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Reads the stored identity; a failed read (the API, or a Role not bound yet) is tried again.
async fn load_until_done(store: &Store) -> Option<Identity> {
    let mut failures = 0;
    loop {
        match store.load().await {
            Ok(stored) => return stored,
            Err(error) => {
                failures += 1;
                let wait = backoff(failures);
                tracing::warn!(%error, retry_in_s = wait.as_secs(), "reading the identity failed; trying again");
                tokio::time::sleep(wait).await;
            }
        }
    }
}

async fn save_until_done(store: &Store, identity: &Identity) {
    let mut failures = 0;
    while let Err(error) = store.save(identity).await {
        failures += 1;
        let wait = backoff(failures);
        tracing::warn!(%error, retry_in_s = wait.as_secs(), "storing the identity failed; trying again");
        tokio::time::sleep(wait).await;
    }
}

/// The wait after the `failures`-th failure: 1 min, doubled each time, at most 1 h.
fn backoff(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(6);
    (FIRST_RETRY * 2_u32.pow(doublings)).min(LONGEST_RETRY)
}

/// The time until half the certificate's lifetime; zero when that has passed.
fn renewal_due(certificate: &[u8], now: i64) -> Option<Duration> {
    let (_, parsed) = X509Certificate::from_der(certificate).ok()?;
    let validity = parsed.validity();
    let (start, end) = (
        validity.not_before.timestamp(),
        validity.not_after.timestamp(),
    );
    let due = start + (end - start) / 2;
    Some(Duration::from_secs(u64::try_from(due - now).unwrap_or(0)))
}

/// The CA fingerprint that a token carries; `None` when the token is not in the v1 form.
fn token_fingerprint(token: &str) -> Option<[u8; 32]> {
    let mut parts = token.split('.');
    let (Some(TOKEN_PREFIX), Some(_), Some(fingerprint), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    URL_SAFE_NO_PAD.decode(fingerprint).ok()?.try_into().ok()
}

fn token_sha256(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn now() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests;
