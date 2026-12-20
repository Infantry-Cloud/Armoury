//! Story 4.10 signers: a cosign key pair made at run time, and the real `cosign sign` that pushes
//! its signature of a digest to the registry stub, in either form that cosign can write.

use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use super::super::{
    TestResult,
    bundle::{KeyPair, Workspace, cosign},
    checkpoints::key::der_of,
    registry_stub::RegistryStub,
    secret,
};

/// How cosign stores a signature in the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A Sigstore bundle attached as a referrer: what the pinned cosign writes by default.
    Bundle,
    /// The `sha256-<hex>.sig` tag of cosign 1 and 2.
    Legacy,
}

/// A key pair and the folder that holds it; no key is in the repository.
pub struct Signer {
    work: Workspace,
    pair: KeyPair,
}

impl Signer {
    pub fn generate(label: &str) -> TestResult<Self> {
        let work = Workspace::create(label)?;
        let pair = KeyPair::generate(&work.path, "cosign", &secret())?;
        Ok(Self { work, pair })
    }

    /// The PEM public key, as an admin pastes it into the policy.
    pub fn public_pem(&self) -> TestResult<String> {
        Ok(std::fs::read_to_string(&self.pair.public)?)
    }

    /// The encrypted private key file: text that no policy may hold.
    pub fn private_pem(&self) -> TestResult<String> {
        Ok(std::fs::read_to_string(&self.pair.private)?)
    }

    /// `sha256:<hex>` of the public key's DER: how a result names this signer.
    pub fn fingerprint(&self) -> TestResult<String> {
        let der = der_of(&self.public_pem()?)?;
        Ok(format!("sha256:{}", hex::encode(Sha256::digest(der))))
    }

    /// Signs `repository@digest` in `registry` and pushes the signature there, with the registry's
    /// `credentials` (user, password) when it asks for them. No transparency log entry is made.
    pub fn sign(
        &self,
        registry: &RegistryStub,
        credentials: Option<(&str, &str)>,
        repository: &str,
        digest: &str,
        form: Form,
    ) -> TestResult {
        let authority = registry.authority();
        let mut command = Command::new(cosign()?);
        command
            .env_clear()
            .env("HOME", &self.work.path)
            .env("COSIGN_PASSWORD", &self.pair.password)
            // NOTE: a closed port, so a signing run never reaches Sigstore; loopback is never proxied.
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .env("HTTP_PROXY", "http://127.0.0.1:1")
            .current_dir(&self.work.path)
            .args(["sign", "--yes", "--allow-http-registry", "--key"])
            .arg(&self.pair.private)
            .args(["--tlog-upload=false", "--use-signing-config=false"]);
        if form == Form::Legacy {
            command.arg("--new-bundle-format=false");
        }
        if let Some((user, password)) = credentials {
            command.args(["--registry-username", user, "--registry-password", password]);
        }
        let output = command
            .arg(format!("{authority}/{repository}@{digest}"))
            .stdin(Stdio::null())
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("cosign sign {repository}@{digest}: {stderr}").into());
        }
        if signature_tags(registry, repository, digest).is_empty() {
            return Err(format!("cosign pushed no signature of {digest}").into());
        }
        Ok(())
    }
}

/// The tags that hold signatures of `digest`: `sha256-<hex>` (referrers) and `sha256-<hex>.sig`.
pub fn signature_tags(
    registry: &RegistryStub,
    repository: &str,
    digest: &str,
) -> Vec<(String, String)> {
    registry.tags_from(repository, &digest.replacen(':', "-", 1))
}

/// Serves every signature of `signed` as a signature of `other` too: what a registry that swaps
/// signatures between two digests shows. An error when `signed` has no signature.
pub fn copy_signatures(
    registry: &RegistryStub,
    repository: &str,
    signed: &str,
    other: &str,
) -> TestResult {
    let (from, to) = (signed.replacen(':', "-", 1), other.replacen(':', "-", 1));
    let tags = signature_tags(registry, repository, signed);
    if tags.is_empty() {
        return Err(format!("{signed} has no signature to copy").into());
    }
    for (tag, target) in tags {
        registry.tag(repository, &tag.replacen(&from, &to, 1), &target);
    }
    Ok(())
}
