//! The control-plane signing key (Story 4.11): read from the mounted Secret at start, kept in memory
//! as a cosign key under a password, and the public keys that checkpoint verification trusts.

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use super::{Cosign, Error, der_of};
use crate::tools;

/// The folder of the mounted signing Secret (chart: `/etc/armoury/signing`).
pub const KEY_DIR_SETTING: &str = "ARMOURY_SIGNING_KEY_DIR";
/// PEM public keys of earlier signing keys (chart: `control-plane.signing.previousPublicKeys`).
pub const PREVIOUS_KEYS_SETTING: &str = "ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS";
/// The key that the chart generates with `genPrivateKey "ecdsa"` (SEC 1 PEM).
const CHART_KEY: &str = "signing-key.pem";
/// An operator Secret in the layout of cosign's `k8s://` keys.
const COSIGN_KEY: &str = "cosign.key";
const COSIGN_PASSWORD: &str = "cosign.password";
pub const KEY_FOLDER: &str = "armoury-signing-key-";
/// The SubjectPublicKeyInfo DER prefix of an uncompressed ECDSA P-256 key; 64 key bytes follow.
const P256_PREFIX: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04,
];
const PEM_BEGIN: &str = "-----BEGIN PUBLIC KEY-----";
const PEM_END: &str = "-----END PUBLIC KEY-----";

/// An ECDSA P-256 public key: its PEM in the standard form and `sha256:<hex>` of its DER.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey {
    pub pem: String,
    pub fingerprint: String,
}

impl PublicKey {
    /// Reads one PEM public key; only ECDSA P-256, the keys that cosign makes, is accepted.
    pub fn from_pem(pem: &str) -> Result<Self, String> {
        let der = der_of(pem).ok_or("it is not a PEM public key")?;
        if der.len() != P256_PREFIX.len() + 64 || !der.starts_with(&P256_PREFIX) {
            return Err("it is not an ECDSA P-256 public key".to_owned());
        }
        let body = STANDARD.encode(&der);
        let lines: Vec<&str> = body
            .as_bytes()
            .chunks(64)
            .filter_map(|line| std::str::from_utf8(line).ok())
            .collect();
        Ok(Self {
            pem: format!("{PEM_BEGIN}\n{}\n{PEM_END}\n", lines.join("\n")),
            fingerprint: format!("sha256:{}", hex::encode(Sha256::digest(&der))),
        })
    }

    /// The hint that cosign writes for this key: base64 of the SHA-256 of its DER.
    pub fn hint(&self) -> String {
        let digest = self.fingerprint.strip_prefix("sha256:").unwrap_or_default();
        STANDARD.encode(hex::decode(digest).unwrap_or_default())
    }
}

/// The private key as an encrypted cosign key and its password; `Debug` shows the public key only.
#[derive(Clone)]
pub struct SigningKey {
    encrypted: Arc<[u8]>,
    password: Arc<str>,
    public: PublicKey,
}

impl std::fmt::Debug for SigningKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SigningKey")
            .field("fingerprint", &self.public.fingerprint)
            .field("private_key", &"[redacted]")
            .finish()
    }
}

impl SigningKey {
    /// Reads the key in `dir`: an operator's `cosign.key` with `cosign.password`, else the chart's
    /// `signing-key.pem`, which cosign imports under a random password that only memory holds.
    pub async fn load(cosign: &Cosign, dir: &Path) -> Result<Self, Error> {
        let refuse = |reason: String| Error::Key(dir.display().to_string(), reason);
        std::fs::read_dir(dir).map_err(|error| refuse(format!("the folder: {error}")))?;
        let folder = tools::RunFolder::create(&cosign.scratch, KEY_FOLDER)
            .map_err(|error| refuse(error.to_string()))?;
        let read = |name: &str| {
            std::fs::read(dir.join(name)).map_err(|error| refuse(format!("{name}: {error}")))
        };
        let (encrypted, password, public) = if dir.join(COSIGN_KEY).is_file() {
            let encrypted = read(COSIGN_KEY)?;
            let password = String::from_utf8(read(COSIGN_PASSWORD)?)
                .map_err(|_| refuse(format!("{COSIGN_PASSWORD} is not text")))?;
            let key = folder.path().join("signing.key");
            write(&key, &encrypted)?;
            let args = vec![
                "public-key".to_owned(),
                "--key".to_owned(),
                key.display().to_string(),
            ];
            let public = cosign.run(args, Some(&password)).await;
            let public = public.map_err(|error| refuse(format!("cosign public-key: {error}")))?;
            (encrypted, password, public)
        } else if dir.join(CHART_KEY).is_file() {
            let password = random_password().map_err(refuse)?;
            let prefix = folder.path().join("imported");
            let args = vec![
                "import-key-pair".to_owned(),
                "--key".to_owned(),
                super::absolute(&dir.join(CHART_KEY))?,
                "--output-key-prefix".to_owned(),
                prefix.display().to_string(),
            ];
            let imported = cosign.run(args, Some(&password)).await;
            imported.map_err(|error| refuse(format!("cosign import-key-pair: {error}")))?;
            let file = |extension: &str| {
                let path = prefix.with_extension(extension);
                std::fs::read(&path).map_err(|error| refuse(format!("{extension}: {error}")))
            };
            (file("key")?, password, file("pub")?)
        } else {
            return Err(refuse(format!(
                "it holds neither {COSIGN_KEY} nor {CHART_KEY}"
            )));
        };
        let public = std::str::from_utf8(&public)
            .map_err(|_| refuse("cosign gave no PEM public key".to_owned()))
            .and_then(|pem| PublicKey::from_pem(pem).map_err(refuse))?;
        Ok(Self {
            encrypted: encrypted.into(),
            password: password.into(),
            public,
        })
    }

    pub fn public(&self) -> &PublicKey {
        &self.public
    }

    /// The Sigstore bundle of `blob`; the key exists on disk only in the run folder of this call.
    pub async fn sign(&self, cosign: &Cosign, blob: &[u8]) -> Result<String, Error> {
        let folder = tools::RunFolder::create(&cosign.scratch, KEY_FOLDER)?;
        let (key, statement, signature) = (
            folder.path().join("signing.key"),
            folder.path().join("statement"),
            folder.path().join("statement.sigstore.json"),
        );
        write(&key, &self.encrypted)?;
        write(&statement, blob)?;
        let nested = Cosign {
            program: cosign.program.clone(),
            scratch: folder.path().to_owned(),
        };
        let key_path = key.display().to_string();
        nested
            .sign_blob(&key_path, &self.password, &statement, &signature)
            .await?;
        std::fs::read_to_string(&signature).map_err(|error| super::at(&signature, error))
    }
}

/// The public keys that verification trusts, and the signatures that already verified.
#[derive(Clone, Debug)]
pub struct Trust {
    keys: Arc<Vec<PublicKey>>,
    /// SHA-256 of (statement, signature, key) that cosign verified, so each verifies once.
    /// ponytail: grows by one digest per checkpoint (32 bytes a day); fine for decades.
    verified: Arc<Mutex<HashSet<[u8; 32]>>>,
}

impl Trust {
    /// The key in use and the operator's previous keys; never a key that the database holds.
    pub fn new(current: &PublicKey, previous: Vec<PublicKey>) -> Self {
        let mut keys = vec![current.clone()];
        for key in previous {
            if !keys
                .iter()
                .any(|known| known.fingerprint == key.fingerprint)
            {
                keys.push(key);
            }
        }
        Self {
            keys: Arc::new(keys),
            verified: Arc::default(),
        }
    }

    /// True when the trusted key named `fingerprint` verifies `signature` over `statement`;
    /// false for an untrusted key or a signature that does not verify. Err: cosign did not run.
    pub async fn verifies(
        &self,
        cosign: &Cosign,
        fingerprint: &str,
        statement: &[u8],
        signature: &[u8],
    ) -> Result<bool, Error> {
        let Some(key) = self.keys.iter().find(|key| key.fingerprint == fingerprint) else {
            return Ok(false);
        };
        let digest = cache_key(statement, signature, key);
        if self.cache().contains(&digest) {
            return Ok(true);
        }
        let folder = tools::RunFolder::create(&cosign.scratch, KEY_FOLDER)?;
        let paths = ["key.pub", "statement", "statement.sigstore.json"]
            .map(|name| folder.path().join(name));
        for (path, bytes) in paths.iter().zip([key.pem.as_bytes(), statement, signature]) {
            write(path, bytes)?;
        }
        let nested = Cosign {
            program: cosign.program.clone(),
            scratch: folder.path().to_owned(),
        };
        match nested.verify_blob(&paths[0], &paths[1], &paths[2]).await {
            Ok(()) => {
                self.cache().insert(digest);
                Ok(true)
            }
            // NOTE: a cosign that a signal ended (no exit status) gave no verdict: an error, not a refusal.
            Err(Error::Tool(tools::Error::Exit { code: Some(_), .. }) | Error::Malformed(_)) => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashSet<[u8; 32]>> {
        self.verified.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The previous public keys from `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS`; Err for a bad block.
pub fn previous_from_env() -> Result<Vec<PublicKey>, Error> {
    let text = std::env::var(PREVIOUS_KEYS_SETTING).unwrap_or_default();
    public_keys(&text).map_err(Error::PreviousKeys)
}

/// Every PEM public key block of `text`; only whitespace may stand between the blocks.
pub fn public_keys(text: &str) -> Result<Vec<PublicKey>, String> {
    let mut keys = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let block = rest
            .strip_prefix(PEM_BEGIN)
            .and_then(|body| body.split_once(PEM_END))
            .map(|(body, after)| (format!("{PEM_BEGIN}{body}{PEM_END}"), after));
        let Some((pem, after)) = block else {
            return Err(format!("block {} is not a PEM public key", keys.len() + 1));
        };
        keys.push(
            PublicKey::from_pem(&pem)
                .map_err(|reason| format!("block {}: {reason}", keys.len() + 1))?,
        );
        rest = after.trim_start();
    }
    Ok(keys)
}

fn cache_key(statement: &[u8], signature: &[u8], key: &PublicKey) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in [statement, signature, key.pem.as_bytes()] {
        hasher.update(Sha256::digest(part));
    }
    hasher.finalize().into()
}

fn random_password() -> Result<String, String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| format!("no random password: {error}"))?;
    Ok(hex::encode(bytes))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|error| super::at(path, error))
}

#[cfg(test)]
mod tests;
