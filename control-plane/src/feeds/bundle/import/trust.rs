//! The public keys that a bundle import trusts (chart `control-plane.feeds.bundle.trustedPublicKeys`):
//! read once at start, apart from the checkpoint keys, and the one key that a signature's hint names.

use std::sync::Arc;

use crate::signing::{self, PublicKey};

/// PEM public keys, one block after another (chart `control-plane.feeds.bundle.trustedPublicKeys`).
pub const SETTING: &str = "ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS";
pub const CHART_VALUE: &str = "control-plane.feeds.bundle.trustedPublicKeys";
pub const UNTRUSTED: &str = "signed by a key that this instance does not trust";

#[derive(Clone, Debug, Default)]
pub struct TrustedKeys(Arc<Vec<PublicKey>>);

impl TrustedKeys {
    /// The keys of `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`; Err names the setting and the bad block.
    pub fn from_env() -> Result<Self, String> {
        Self::parse(&std::env::var(SETTING).unwrap_or_default())
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let keys = signing::public_keys(text).map_err(|reason| format!("{SETTING}: {reason}"))?;
        Ok(Self(Arc::new(keys)))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Err when no key is trusted: then every import is refused, naming the chart value.
    pub fn any(&self) -> Result<(), String> {
        if self.0.is_empty() {
            return Err(format!(
                "this instance trusts no bundle key: add the operator's public key to {CHART_VALUE}"
            ));
        }
        Ok(())
    }

    /// The trusted key whose hint (base64 SHA-256 of its DER) is `hint`.
    /// NOTE: chosen by hint, not by trying each key, so a corrupt bundle keeps its own reason.
    pub fn by_hint(&self, hint: &str) -> Result<&PublicKey, String> {
        self.0
            .iter()
            .find(|key| key.hint() == hint)
            .ok_or_else(|| format!("the bundle is {UNTRUSTED}; its key is not in {CHART_VALUE}"))
    }
}
