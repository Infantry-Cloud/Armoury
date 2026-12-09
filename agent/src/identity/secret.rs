//! The agent's one Secret in its own namespace: its key, its certificate and the CA, so a Pod
//! restart keeps the identity. The key never leaves the cluster. The chart makes the Secret empty;
//! the agent only reads it and patches its `data` (DW-121), so it needs no `create`.

use std::collections::BTreeMap;

use k8s_openapi::{ByteString, api::core::v1::Secret};
use kube::{
    Api,
    api::{Patch, PatchParams},
};

use super::{Error, Identity, backoff};

const KEY: &str = "key";
const CERTIFICATE: &str = "certificate";
const CA: &str = "ca";
/// SHA-256 of the token that made this identity, so a new token in the values enrols again.
const TOKEN_SHA256: &str = "token-sha256";

/// The identity Secret `name` in the agent's namespace.
pub struct Store {
    secrets: Api<Secret>,
    name: String,
}

impl Store {
    pub fn new(client: kube::Client, name: String) -> Self {
        Self {
            secrets: Api::default_namespaced(client),
            name,
        }
    }

    /// The stored identity; `None` when one of its values is missing. A missing Secret is an error:
    /// `save` cannot create it, so the agent must not enrol (and spend its token) before it exists.
    pub async fn load(&self) -> Result<Option<Identity>, Error> {
        let secret = self.secrets.get(&self.name).await?;
        Ok(identity(&secret.data.unwrap_or_default()))
    }

    /// Writes `identity` into the chart-made Secret with a merge patch of its `data`; a missing
    /// Secret is an error that `save_until_done` logs and tries again.
    pub async fn save(&self, identity: &Identity) -> Result<(), Error> {
        let patch = Secret {
            data: Some(data(identity)),
            ..Secret::default()
        };
        self.secrets
            .patch(&self.name, &PatchParams::default(), &Patch::Merge(&patch))
            .await?;
        Ok(())
    }

    /// Reads the stored identity; a failed read (the API, a Role not bound yet, or the chart-made
    /// Secret not there yet) is tried again.
    pub async fn load_until_done(&self) -> Option<Identity> {
        let mut failures = 0;
        loop {
            match self.load().await {
                Ok(stored) => return stored,
                Err(error) => {
                    failures += 1;
                    let wait = backoff(failures);
                    tracing::warn!(%error, secret = %self.name, retry_in_s = wait.as_secs(), "reading the identity Secret failed; trying again");
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }

    pub async fn save_until_done(&self, identity: &Identity) {
        let mut failures = 0;
        while let Err(error) = self.save(identity).await {
            failures += 1;
            let wait = backoff(failures);
            tracing::warn!(%error, secret = %self.name, retry_in_s = wait.as_secs(), "storing the identity in the chart-made Secret failed; trying again");
            tokio::time::sleep(wait).await;
        }
    }
}

/// The Secret data of `identity`.
pub(super) fn data(identity: &Identity) -> BTreeMap<String, ByteString> {
    let mut data = BTreeMap::from([
        (KEY.to_owned(), ByteString(identity.key_der.clone())),
        (
            CERTIFICATE.to_owned(),
            ByteString(identity.certificate_der.clone()),
        ),
        (CA.to_owned(), ByteString(identity.ca_der.clone())),
    ]);
    if let Some(hash) = &identity.token_sha256 {
        data.insert(
            TOKEN_SHA256.to_owned(),
            ByteString(hash.clone().into_bytes()),
        );
    }
    data
}

/// The identity in Secret `data`; `None` when the key, the certificate or the CA is missing.
pub(super) fn identity(data: &BTreeMap<String, ByteString>) -> Option<Identity> {
    let value = |key: &str| data.get(key).map(|bytes| bytes.0.clone());
    Some(Identity {
        key_der: value(KEY)?,
        certificate_der: value(CERTIFICATE)?,
        ca_der: value(CA)?,
        token_sha256: value(TOKEN_SHA256).and_then(|bytes| String::from_utf8(bytes).ok()),
    })
}

#[cfg(test)]
mod tests;
