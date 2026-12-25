//! Inventory capability: registry and package feed connections, their sealed credentials and the
//! artifacts they enumerate.

mod api;
mod connections;
mod connector;
mod discovery;
mod enumerate;
mod packages;
mod providers;
mod reenumerate;
mod registry;
mod sbom;
mod signatures;
mod software;
mod store;
mod validate;

#[cfg(test)]
mod stub_server;

use std::fmt;

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode, FailureCode};
use base64::Engine;
use reqwest::Url;
use serde::{Deserialize, Serialize};

pub use enumerate::{Enumerator, QUEUE, backoff};
pub(crate) use packages::{encoded_path, purl, pypi_name};
pub(crate) use providers::DOCKER_HUB_HOSTS;
pub use providers::Endpoints;
pub use reenumerate::{Reenumerator, interval_from_env, periodic_job};
#[cfg(test)]
pub(crate) use sbom::keys::package_keys;
pub(crate) use sbom::keys::{cpe_product, match_keys};
pub use sbom::{
    Generator, SBOM_QUEUE, index_missing_keys, sweep_run_folders, syft_timeout,
    workers as sbom_workers,
};
pub use signatures::{
    Checker as SignatureChecker, QUEUE as SIGNATURE_QUEUE, Signatures,
    WORKERS as SIGNATURE_WORKERS, sweep_run_folders as sweep_signature_folders,
};
pub use software::Software;
pub(crate) use software::VERSION as SOFTWARE_VERSION;
pub(crate) use software::deployment::{COPY, running_match};
pub(crate) use software::host;
pub use store::Store;

use crate::{
    blob,
    keyring::{self, MasterKeys},
    tools,
};
use providers::ProviderTarget;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("inventory store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("credentials: {0}")]
    Keyring(#[from] keyring::Error),
    #[error("job queue: {0}")]
    Queue(#[from] riverqueue::Error),
    #[error("JSON: {0}")]
    Json(serde_json::Error),
    #[error("a stored {field} {value:?} is not in the contract")]
    UnknownValue { field: &'static str, value: String },
    #[error("{}: {}", .0.code, .0.message)]
    Registry(Failure),
    /// A package archive that is not used: a checksum mismatch, a path or link out, too large.
    #[error("package archive: {0}")]
    Archive(String),
    /// A signature check that could not run (Story 4.10): recorded as `failed`, then retried.
    #[error("the signature check could not run: {0}")]
    Unchecked(String),
    #[error("Syft: {0}")]
    Tool(#[from] tools::Error),
    #[error("object store: {0}")]
    Blob(#[from] blob::Error),
    /// The client stops: River makes the job available again without using an attempt.
    #[error("job stopped: {0}")]
    Cancelled(#[from] riverqueue::WorkCancelled),
    #[error("the job runs without its queue client, so it cannot enqueue")]
    Detached,
    #[error("the attempt did not finish within {} s", .0.as_secs())]
    Late(std::time::Duration),
    /// A shared posture read (state, trend, freshness) of the Software answers.
    #[error("{0}")]
    Posture(#[from] crate::posture::Error),
    /// The shared read of the ledger (Story 5.5).
    #[error("{0}")]
    Trail(#[from] crate::evidence::Error),
}

/// Why a registry or provider call failed: the stable code and the registry's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: FailureCode,
    pub message: String,
}

/// The longest failure message kept; a registry error body can be a whole HTML page.
const MESSAGE_LIMIT: usize = 500;

impl Failure {
    pub fn new(code: FailureCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// The failure as it may be shown, logged or stored: secrets redacted first, then cut to its
    /// head, so a secret that crosses the cut leaves no prefix behind.
    pub fn redacted(self, secrets: &[String]) -> Self {
        let mut message = without(self.message, secrets);
        if message.len() > MESSAGE_LIMIT {
            let cut = (0..=MESSAGE_LIMIT)
                .rev()
                .find(|at| message.is_char_boundary(*at))
                .unwrap_or(0);
            message.truncate(cut);
        }
        Self {
            code: self.code,
            message,
        }
    }

    /// As `redacted`, but keeps the message's tail: a tool's last words name its failure.
    pub fn redacted_tail(self, secrets: &[String]) -> Self {
        let message = without(self.message, secrets);
        let start = (message.len().saturating_sub(MESSAGE_LIMIT)..=message.len())
            .find(|at| message.is_char_boundary(*at))
            .unwrap_or(message.len());
        Self {
            code: self.code,
            message: message.get(start..).unwrap_or_default().to_owned(),
        }
    }
}

/// `text` with every secret replaced, a longer secret first, so a shorter one inside it cannot
/// leave its remainder.
fn without(text: String, secrets: &[String]) -> String {
    let mut ordered: Vec<&String> = secrets.iter().filter(|secret| !secret.is_empty()).collect();
    ordered.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    ordered.into_iter().fold(text, |text, secret| {
        text.replace(secret.as_str(), "[redacted]")
    })
}

/// Read-only registry credentials; `Debug` never shows a value.
#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Credentials {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_access_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_account_key: Option<String>,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Credentials { <redacted> }")
    }
}

impl Credentials {
    /// Every secret value, also the Basic header form (base64 of `user:password`).
    fn secrets(&self) -> Vec<String> {
        let mut secrets: Vec<String> = [
            &self.password,
            &self.secret_access_key,
            &self.service_account_key,
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
        if let (Some(user), Some(password)) = (&self.username, &self.password) {
            secrets.push(basic_header_value(user, password));
        }
        secrets
    }
}

/// The base64 `user:password` of a Basic `Authorization` header, which a registry may echo.
fn basic_header_value(user: &str, password: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"))
}

/// What enumeration needs to reach one registry or feed: the checked input of a connection.
#[derive(Clone, Debug)]
pub struct Target {
    pub kind: ConnectionKind,
    pub url: Url,
    pub auth_type: AuthType,
    pub mode: DiscoveryMode,
    pub provider: Option<ProviderTarget>,
    pub repositories: Vec<String>,
}

/// The inventory dependencies that `main.rs` builds once: rows, keys, registry endpoints and the
/// object store of the SBOMs.
#[derive(Clone, Debug)]
pub struct Inventory {
    pub store: Store,
    pub keys: MasterKeys,
    pub endpoints: Endpoints,
    pub blob: blob::Store,
}

impl Inventory {
    pub fn new(store: Store, keys: MasterKeys, endpoints: Endpoints, blob: blob::Store) -> Self {
        Self {
            store,
            keys,
            endpoints,
            blob,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_redacted_before_the_message_is_cut() {
        // NOTE: a run-time suffix, so no password is a literal in the source (CodeQL).
        let password = "p4ssw0rd-".to_owned() + &uuid::Uuid::now_v7().simple().to_string();
        let credentials = Credentials {
            username: Some("reader".to_owned()),
            password: Some(password.clone()),
            ..Credentials::default()
        };
        let header = basic_header_value("reader", &password);
        // The password crosses the 500-byte cut; the header and a session token are echoed too.
        let echoed = format!(
            "{} {password} Basic {header} Bearer session-token",
            "e".repeat(490)
        );
        let mut secrets = credentials.secrets();
        secrets.push("session-token".to_owned());
        let failure = Failure::new(FailureCode::ProviderError, echoed).redacted(&secrets);
        assert!(failure.message.len() <= MESSAGE_LIMIT);
        assert!(!failure.message.contains("p4ss"));
        let whole = Failure::new(
            FailureCode::ProviderError,
            format!("Basic {header} Bearer session-token {password}"),
        )
        .redacted(&secrets);
        assert_eq!(
            whole.message,
            "Basic [redacted] Bearer [redacted] [redacted]"
        );
    }
}
