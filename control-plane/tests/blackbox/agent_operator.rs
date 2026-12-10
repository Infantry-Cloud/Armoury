//! Story 3.4 helper (DW-115): an operator's CA, as a corporate PKI issues the agent port's server
//! certificate: a root, an intermediate and a leaf, with the files of a `kubernetes.io/tls` Secret.

use std::path::PathBuf;

use base64::{Engine, engine::general_purpose::STANDARD};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair,
};

use super::{
    TestResult,
    agent_identity::{AgentKey, identity_signed_by},
    nanos,
};

/// The files that `ARMOURY_AGENT_TLS_CERT_FILE` and `ARMOURY_AGENT_TLS_KEY_FILE` name.
pub const CERT_FILE: &str = "ARMOURY_AGENT_TLS_CERT_FILE";
pub const KEY_FILE: &str = "ARMOURY_AGENT_TLS_KEY_FILE";

/// An operator's chain for one host; dropping it removes its files.
pub struct Operator {
    /// What an agent's CA bundle holds.
    pub root_der: Vec<u8>,
    pub intermediate_der: Vec<u8>,
    pub leaf_der: Vec<u8>,
    /// `tls.crt`: the leaf, then the intermediate.
    pub cert_file: PathBuf,
    /// `tls.key`: the leaf's key as PKCS #8.
    pub key_file: PathBuf,
    folder: PathBuf,
    intermediate: CertificateParams,
    intermediate_key: KeyPair,
}

fn authority(name: &str) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, name);
    params
}

/// The PEM form of `der` under `label` (`CERTIFICATE`, `PRIVATE KEY`).
pub fn pem(label: &str, der: &[u8]) -> String {
    let encoded = STANDARD.encode(der);
    let lines: Vec<&str> = encoded
        .as_bytes()
        .chunks(64)
        .filter_map(|line| std::str::from_utf8(line).ok())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

impl Operator {
    /// A new root, an intermediate from it, and a server certificate for `host` from the intermediate.
    pub fn new(host: &str) -> TestResult<Self> {
        let (root, root_key) = (authority("Operator root CA"), KeyPair::generate()?);
        let root_der = root.self_signed(&root_key)?.der().to_vec();
        let (intermediate, intermediate_key) =
            (authority("Operator issuing CA"), KeyPair::generate()?);
        let intermediate_der = intermediate
            .signed_by(&intermediate_key, &Issuer::from_params(&root, &root_key))?
            .der()
            .to_vec();
        let leaf_key = KeyPair::generate()?;
        let mut leaf = CertificateParams::new(vec![host.to_owned()])?;
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let issuer = Issuer::from_params(&intermediate, &intermediate_key);
        let leaf_der = leaf.signed_by(&leaf_key, &issuer)?.der().to_vec();

        // The process ID too: the tests run in parallel processes and can start in the same clock tick.
        let name = format!("armoury-agent-tls-{}-{}", std::process::id(), nanos());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder)?;
        let (cert_file, key_file) = (folder.join("tls.crt"), folder.join("tls.key"));
        let chain = pem("CERTIFICATE", &leaf_der) + &pem("CERTIFICATE", &intermediate_der);
        std::fs::write(&cert_file, chain)?;
        std::fs::write(&key_file, pem("PRIVATE KEY", &leaf_key.serialize_der()))?;
        Ok(Self {
            root_der,
            intermediate_der,
            leaf_der,
            cert_file,
            key_file,
            folder,
            intermediate,
            intermediate_key,
        })
    }

    /// A client certificate with the URI name `uri` from the operator's issuing CA: valid in the
    /// operator's PKI, but never an agent identity.
    pub fn client(&self, uri: &str) -> TestResult<(Vec<u8>, AgentKey)> {
        let issuer = Issuer::from_params(&self.intermediate, &self.intermediate_key);
        identity_signed_by(uri, &issuer)
    }

    /// The `serve` settings that make the port present this chain.
    pub fn env(&self) -> [(&'static str, String); 2] {
        [
            (CERT_FILE, self.cert_file.display().to_string()),
            (KEY_FILE, self.key_file.display().to_string()),
        ]
    }
}

impl Drop for Operator {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
