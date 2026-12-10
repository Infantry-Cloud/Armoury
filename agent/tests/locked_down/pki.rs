//! Test certificate authorities: the control plane's built-in agent CA (client certificates, the
//! token's fingerprint, the built-in server certificate) and an operator's CA for the server chain.

use agent_proto::port::TOKEN_PREFIX;
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, DistinguishedName,
    DnType, IsCa, Issuer, KeyPair, PublicKeyData,
};
use sha2::{Digest, Sha256};

use crate::TestResult;

/// A certificate and its key, both DER (the key as PKCS #8).
#[derive(Clone)]
pub struct Pair {
    pub certificate_der: Vec<u8>,
    pub key_der: Vec<u8>,
}

pub struct Ca {
    params: CertificateParams,
    key: KeyPair,
    pub der: Vec<u8>,
}

impl Ca {
    pub fn new(name: &str) -> TestResult<Self> {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, name);
        let key = KeyPair::generate()?;
        let der = params.self_signed(&key)?.der().to_vec();
        Ok(Self { params, key, der })
    }

    /// An issuing CA `name` below this one, as an operator's PKI has.
    pub fn issuing(&self, name: &str) -> TestResult<Self> {
        let mut issuing = Self::new(name)?;
        let issuer = Issuer::from_params(&self.params, &self.key);
        issuing.der = issuing
            .params
            .signed_by(&issuing.key, &issuer)?
            .der()
            .to_vec();
        Ok(issuing)
    }

    /// A certificate for the DNS name `name` with a new key: a server certificate, or an agent's
    /// stored client certificate (its validity is rcgen's default, so no renewal is due).
    pub fn leaf(&self, name: &str) -> TestResult<Pair> {
        let key = KeyPair::generate()?;
        let issuer = Issuer::from_params(&self.params, &self.key);
        let certificate =
            CertificateParams::new(vec![name.to_owned()])?.signed_by(&key, &issuer)?;
        Ok(Pair {
            certificate_der: certificate.der().to_vec(),
            key_der: key.serialize_der(),
        })
    }

    /// The client certificate for the key of the CSR `csr_der`, as enrolment issues it.
    pub fn sign(&self, csr_der: &[u8]) -> TestResult<Vec<u8>> {
        let request = CertificateSigningRequestParams::from_der(&csr_der.into())?;
        let issuer = Issuer::from_params(&self.params, &self.key);
        Ok(request.signed_by(&issuer)?.der().to_vec())
    }

    /// An enrollment token that names this CA: `armoury-enroll-v1.<random>.<SHA-256 of its public key>`.
    pub fn token(&self) -> String {
        let fingerprint = Sha256::digest(self.key.subject_public_key_info());
        let random = Sha256::digest(&self.der);
        format!(
            "{TOKEN_PREFIX}.{}.{}",
            URL_SAFE_NO_PAD.encode(random),
            URL_SAFE_NO_PAD.encode(fingerprint)
        )
    }
}

/// The PEM form of a certificate.
pub fn pem(der: &[u8]) -> String {
    let encoded = STANDARD.encode(der);
    let lines: Vec<&str> = encoded
        .as_bytes()
        .chunks(64)
        .filter_map(|line| std::str::from_utf8(line).ok())
        .collect();
    format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        lines.join("\n")
    )
}
