//! Signing capability: cosign signs a blob with a key and verifies it offline (key mode, no
//! transparency log); feed bundles and ledger checkpoints (Story 4.11) use it, packs (Story 9.4) later.

mod key;

pub use key::{
    KEY_DIR_SETTING, KEY_FOLDER, PREVIOUS_KEYS_SETTING, PublicKey, SigningKey, Trust,
    previous_from_env, public_keys,
};

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::tools;

/// The Sigstore bundle that `cosign sign-blob --bundle` writes in key mode.
pub const MEDIA_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
/// A KMS key can take a round trip; a key file signs in well under a second.
const TIMEOUT: Duration = Duration::from_secs(120);
const RUN_FOLDER: &str = "armoury-signing-";
/// A Sigstore bundle of one key signature is about 400 bytes.
pub const SIGNATURE_LIMIT: u64 = 64 << 10;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cosign: {0}")]
    Tool(#[from] tools::Error),
    #[error("the public key {0}: {1}")]
    PublicKey(String, String),
    #[error("the signature is not the one cosign writes: {0}")]
    Malformed(String),
    #[error("{0}: {1}")]
    Path(String, std::io::Error),
    #[error("the signing key in {0}: {1}")]
    Key(String, String),
    #[error("{PREVIOUS_KEYS_SETTING}: {0}")]
    PreviousKeys(String),
}

/// The pinned cosign and where its run folders go.
#[derive(Clone, Debug)]
pub struct Cosign {
    pub program: PathBuf,
    pub scratch: PathBuf,
}

impl Cosign {
    /// Signs the exact bytes of `blob` with `key` (a key file or a KMS URI) and writes the Sigstore
    /// bundle `signature`; the key password reaches cosign only as `COSIGN_PASSWORD`.
    pub async fn sign_blob(
        &self,
        key: &str,
        password: &str,
        blob: &Path,
        signature: &Path,
    ) -> Result<(), Error> {
        // cosign runs in its own folder, so a relative key file is resolved here; a KMS URI is no file.
        let key = if Path::new(key).is_file() {
            absolute(Path::new(key))?
        } else {
            key.to_owned()
        };
        let args = vec![
            "sign-blob".to_owned(),
            "--key".to_owned(),
            key,
            "--use-signing-config=false".to_owned(),
            "--tlog-upload=false".to_owned(),
            "--bundle".to_owned(),
            absolute(signature)?,
            absolute(blob)?,
        ];
        self.run(args, Some(password)).await?;
        let read = |path: &Path| std::fs::read(path).map_err(|error| at(path, error));
        let compact = compacted(&read(signature)?, &read(blob)?)?;
        std::fs::write(signature, compact).map_err(|error| at(signature, error))
    }

    /// Verifies `blob` against the Sigstore bundle `signature` with the PEM public key `public`,
    /// offline, then refuses any byte of `signature` that cosign does not check.
    pub async fn verify_blob(
        &self,
        public: &Path,
        blob: &Path,
        signature: &Path,
    ) -> Result<(), Error> {
        let args = vec![
            "verify-blob".to_owned(),
            "--key".to_owned(),
            absolute(public)?,
            "--bundle".to_owned(),
            absolute(signature)?,
            "--insecure-ignore-tlog=true".to_owned(),
            absolute(blob)?,
        ];
        self.run(args, None).await?;
        let unreadable = |error: std::io::Error| Error::Malformed(error.to_string());
        let pem = std::fs::read_to_string(public)
            .map_err(|error| Error::PublicKey(public.display().to_string(), error.to_string()))?;
        let der = der_of(&pem).ok_or_else(|| {
            Error::PublicKey(
                public.display().to_string(),
                "it is not a PEM public key".to_owned(),
            )
        })?;
        check_strictly(
            &std::fs::read(signature).map_err(unreadable)?,
            &std::fs::read(blob).map_err(unreadable)?,
            &der,
        )
    }

    /// Runs cosign in its own run folder and gives its stdout.
    async fn run(&self, args: Vec<String>, password: Option<&str>) -> Result<Vec<u8>, Error> {
        let folder =
            tools::RunFolder::create(&self.scratch, RUN_FOLDER).map_err(|error| match error {
                tools::Error::Io(error) => at(&self.scratch, error),
                other => Error::Tool(other),
            })?;
        let home = folder.path().display().to_string();
        let mut env = vec![
            ("HOME".to_owned(), home.clone()),
            ("TMPDIR".to_owned(), home),
        ];
        if let Some(password) = password {
            env.push(("COSIGN_PASSWORD".to_owned(), password.to_owned()));
        }
        let invocation = tools::Invocation {
            program: &self.program,
            args,
            env,
            timeout: TIMEOUT,
            workdir: folder.path(),
        };
        let output = tools::run(invocation).await.map_err(|error| match error {
            tools::Error::Exit { code, stderr } => tools::Error::Exit {
                code,
                stderr: tools::steady(stderr.trim(), folder.path()).replace('\n', " "),
            },
            other => other,
        })?;
        Ok(output.stdout)
    }
}

/// The Sigstore bundle v0.3 of a key signature, field for field as cosign writes it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SigstoreBundle {
    media_type: String,
    verification_material: Material,
    message_signature: MessageSignature,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Material {
    public_key: Hint,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hint {
    hint: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MessageSignature {
    message_digest: MessageDigest,
    signature: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageDigest {
    algorithm: String,
    digest: String,
}

/// Why a signature that cosign wrote for a key other than ECDSA P-256 is refused.
const P256_ONLY: &str = "only ECDSA P-256 keys from `cosign generate-key-pair` are supported";

/// NOTE: cosign 3.1.6 accepts a changed hint, a `v0.2` media type and non-canonical base64, so a
/// verified signature file must also be exactly what cosign writes for this key and blob.
fn check_strictly(signature: &[u8], blob: &[u8], public_der: &[u8]) -> Result<(), Error> {
    let refuse = |reason: &str| Err(Error::Malformed(reason.to_owned()));
    let Ok(parsed) = serde_json::from_slice::<SigstoreBundle>(signature) else {
        return refuse("it is not a Sigstore bundle of a key signature");
    };
    if serde_json::to_vec(&parsed).ok().as_deref() != Some(signature) {
        return refuse("it is not in cosign's compact form");
    }
    let expected_hint = STANDARD.encode(Sha256::digest(public_der));
    if parsed.verification_material.public_key.hint != expected_hint {
        return refuse("its public-key hint is not the key's");
    }
    signs(&parsed, blob)
}

/// The signature that cosign wrote for `blob`, in the compact form that `check_strictly` requires.
/// NOTE: Go protojson adds a space after some commas, chosen by a hash of the cosign binary.
fn compacted(signature: &[u8], blob: &[u8]) -> Result<Vec<u8>, Error> {
    let Ok(parsed) = serde_json::from_slice::<SigstoreBundle>(signature) else {
        return Err(Error::Malformed(format!(
            "it is not a Sigstore bundle of a key signature: {P256_ONLY}"
        )));
    };
    signs(&parsed, blob)?;
    serde_json::to_vec(&parsed).map_err(|error| Error::Malformed(error.to_string()))
}

/// The media type, a SHA-256 digest of `blob` and a signature in canonical base64.
fn signs(parsed: &SigstoreBundle, blob: &[u8]) -> Result<(), Error> {
    let refuse = |reason: &str| Err(Error::Malformed(reason.to_owned()));
    if parsed.media_type != MEDIA_TYPE {
        return refuse("its media type is not the Sigstore bundle v0.3");
    }
    let message = &parsed.message_signature;
    if message.message_digest.algorithm != "SHA2_256"
        || message.message_digest.digest != STANDARD.encode(Sha256::digest(blob))
    {
        return refuse(&format!(
            "its message digest is not the blob's SHA-256: {P256_ONLY}"
        ));
    }
    let canonical = STANDARD
        .decode(&message.signature)
        .is_ok_and(|bytes| !bytes.is_empty() && STANDARD.encode(bytes) == message.signature);
    if !canonical {
        return refuse("its signature is not canonical base64");
    }
    Ok(())
}

/// `path` from the caller's folder, for a cosign that runs in its own.
fn absolute(path: &Path) -> Result<String, Error> {
    let resolved = std::path::absolute(path).map_err(|error| at(path, error))?;
    Ok(resolved.display().to_string())
}

fn at(path: &Path, error: std::io::Error) -> Error {
    Error::Path(path.display().to_string(), error)
}

/// The public-key hint of a Sigstore bundle of a key signature (base64 SHA-256 of the key's DER);
/// None when it is not one. The hint picks the key; `verify_blob` still checks it strictly.
pub fn hint_of(signature: &[u8]) -> Option<String> {
    let parsed: SigstoreBundle = serde_json::from_slice(signature).ok()?;
    Some(parsed.verification_material.public_key.hint)
}

/// The DER of a `PUBLIC KEY` PEM block.
fn der_of(pem: &str) -> Option<Vec<u8>> {
    let body = pem
        .trim()
        .strip_prefix("-----BEGIN PUBLIC KEY-----")?
        .strip_suffix("-----END PUBLIC KEY-----")?;
    let text: String = body.split_whitespace().collect();
    STANDARD.decode(text).ok().filter(|der| !der.is_empty())
}

#[cfg(test)]
mod tests;
