//! Story 3.1 helpers: an agent's own key and its CSR, a client certificate from an unknown CA,
//! and the fields of a certificate that the tests assert.

use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    PublicKeyData, SanType,
};
use sha2::{Digest, Sha256};
use x509_parser::{extensions::GeneralName, prelude::FromDer, prelude::X509Certificate};

use super::TestResult;

/// An agent's private key (ECDSA P-256). It never leaves the test process.
pub struct AgentKey {
    pair: KeyPair,
}

impl AgentKey {
    pub fn generate() -> TestResult<Self> {
        Ok(Self {
            pair: KeyPair::generate()?,
        })
    }

    /// A CSR for this key that asks for no name.
    pub fn csr(&self) -> TestResult<Vec<u8>> {
        self.request(CertificateParams::default())
    }

    /// A CSR for this key that asks for the URI name `uri`; the control plane must not grant it.
    pub fn csr_claiming(&self, uri: &str) -> TestResult<Vec<u8>> {
        let mut params = CertificateParams::default();
        params.subject_alt_names = vec![SanType::URI(uri.try_into()?)];
        self.request(params)
    }

    fn request(&self, params: CertificateParams) -> TestResult<Vec<u8>> {
        Ok(params.serialize_request(&self.pair)?.der().to_vec())
    }

    /// The public key as a DER SubjectPublicKeyInfo.
    pub fn spki_der(&self) -> Vec<u8> {
        self.pair.subject_public_key_info()
    }

    /// The private key as PKCS #8, for the TLS client only.
    pub fn pkcs8_der(&self) -> Vec<u8> {
        self.pair.serialize_der()
    }
}

/// A client certificate with the URI name `uri` from a CA that the control plane does not know.
pub fn foreign_identity(uri: &str) -> TestResult<(Vec<u8>, AgentKey)> {
    let ca_key = KeyPair::generate()?;
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    identity_signed_by(uri, &Issuer::from_params(&ca, &ca_key))
}

/// A client certificate with the URI name `uri` and a new key, signed by `issuer`.
pub fn identity_signed_by(
    uri: &str,
    issuer: &Issuer<'_, &KeyPair>,
) -> TestResult<(Vec<u8>, AgentKey)> {
    let key = AgentKey::generate()?;
    let mut leaf = CertificateParams::default();
    leaf.subject_alt_names = vec![SanType::URI(uri.try_into()?)];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    let certificate = leaf.signed_by(&key.pair, issuer)?;
    Ok((certificate.der().to_vec(), key))
}

/// The fields of a certificate that the tests assert.
#[derive(Debug)]
pub struct Certificate {
    pub uris: Vec<String>,
    pub dns: Vec<String>,
    /// The public key as a DER SubjectPublicKeyInfo.
    pub spki_der: Vec<u8>,
    /// Unix seconds.
    pub not_before: i64,
    pub not_after: i64,
    pub is_ca: bool,
    /// True when the extended key usage is client authentication and nothing else.
    pub client_auth_only: bool,
    /// SHA-256 of the DER form, in hex: the fingerprint that the ledger records.
    pub sha256: String,
}

impl Certificate {
    pub fn read(der: &[u8]) -> TestResult<Self> {
        let (_, parsed) = X509Certificate::from_der(der)?;
        let mut uris = Vec::new();
        let mut dns = Vec::new();
        if let Some(names) = parsed.subject_alternative_name()? {
            for name in &names.value.general_names {
                match name {
                    GeneralName::URI(uri) => uris.push((*uri).to_owned()),
                    GeneralName::DNSName(host) => dns.push((*host).to_owned()),
                    other => return Err(format!("an unexpected name: {other:?}").into()),
                }
            }
        }
        let client_auth_only = parsed.extended_key_usage()?.is_some_and(|usage| {
            let usage = usage.value;
            let others = [
                usage.any,
                usage.server_auth,
                usage.code_signing,
                usage.email_protection,
                usage.time_stamping,
                usage.ocsp_signing,
            ];
            usage.client_auth && usage.other.is_empty() && !others.contains(&true)
        });
        Ok(Self {
            uris,
            dns,
            spki_der: parsed.public_key().raw.to_vec(),
            not_before: parsed.validity().not_before.timestamp(),
            not_after: parsed.validity().not_after.timestamp(),
            is_ca: parsed.is_ca(),
            client_auth_only,
            sha256: hex::encode(Sha256::digest(der)),
        })
    }

    /// The cluster ID and the generation of the one name `urn:armoury:cluster:<uuid>:<generation>`.
    pub fn cluster(&self) -> TestResult<(String, u64)> {
        let [uri] = self.uris.as_slice() else {
            return Err(format!("not one URI name: {:?}", self.uris).into());
        };
        let rest = uri
            .strip_prefix("urn:armoury:cluster:")
            .ok_or_else(|| format!("not a cluster name: {uri}"))?;
        let (id, generation) = rest
            .split_once(':')
            .ok_or_else(|| format!("no generation in {uri}"))?;
        Ok((id.to_owned(), generation.parse()?))
    }
}

/// SHA-256 of the DER SubjectPublicKeyInfo of a certificate: the fingerprint that a token carries.
pub fn spki_sha256(certificate_der: &[u8]) -> TestResult<Vec<u8>> {
    let (_, parsed) = X509Certificate::from_der(certificate_der)?;
    Ok(Sha256::digest(parsed.public_key().raw).to_vec())
}

/// The DNS names of a certificate.
pub fn dns_names(certificate_der: &[u8]) -> TestResult<Vec<String>> {
    let (_, parsed) = X509Certificate::from_der(certificate_der)?;
    let mut names = Vec::new();
    if let Some(alternative) = parsed.subject_alternative_name()? {
        for name in &alternative.value.general_names {
            if let GeneralName::DNSName(host) = name {
                names.push((*host).to_owned());
            }
        }
    }
    Ok(names)
}
