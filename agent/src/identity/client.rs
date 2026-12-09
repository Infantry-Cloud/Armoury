//! The agent's calls to the agent port: enrol with the token (the server checked against the token's
//! CA fingerprint first) and renew with the client certificate. Bodies are `proto/agent/v1` messages.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub use agent_proto::port::SERVER_NAME;
use agent_proto::{
    port::{ENROLL, PROTOBUF, RENEW},
    v1::{EnrollRequest, IdentityError, IdentityErrorCode, IdentityResponse, RenewRequest},
};
use prost::Message;
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use x509_parser::{prelude::FromDer, prelude::X509Certificate};

use super::{Error, Identity, REQUEST_TIMEOUT};

/// What the control plane trusts the agent with: a new certificate, or why not.
#[derive(Debug)]
pub enum Outcome {
    Issued(IdentityResponse),
    /// The control plane answered with a refusal; another try with the same input fails again.
    Refused(IdentityErrorCode),
}

/// What the agent trusts: the CA that the token names, or the CA it stored at enrolment.
#[derive(Clone, Debug)]
pub enum Anchor {
    Fingerprint([u8; 32]),
    Ca(CertificateDer<'static>),
}

/// Sends the token and a CSR, after the server proved that its CA has the token's fingerprint.
pub async fn enrol(
    address: &str,
    fingerprint: [u8; 32],
    token: &str,
    csr_der: Vec<u8>,
) -> Result<Outcome, Error> {
    let body = EnrollRequest {
        token: token.to_owned(),
        csr_der,
        ..Default::default()
    };
    let verifier = Arc::new(Gateway::new(Anchor::Fingerprint(fingerprint)));
    let config = config(verifier.clone())?.with_no_client_auth();
    post(address, config, ENROLL, body.encode_to_vec(), &verifier).await
}

/// Sends a CSR for a new key over a connection with the current certificate.
pub async fn renew(address: &str, identity: &Identity, csr_der: Vec<u8>) -> Result<Outcome, Error> {
    let body = RenewRequest {
        csr_der,
        ..Default::default()
    };
    let (config, verifier) = mutual(identity)?;
    post(address, config, RENEW, body.encode_to_vec(), &verifier).await
}

/// The client configuration with the stored certificate, trusting only the stored CA; the report
/// stream (Story 3.2) uses it too.
pub fn mutual(identity: &Identity) -> Result<(ClientConfig, Arc<Gateway>), Error> {
    let verifier = Arc::new(Gateway::new(Anchor::Ca(CertificateDer::from(
        identity.ca_der.clone(),
    ))));
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(identity.key_der.clone()));
    let chain = vec![CertificateDer::from(identity.certificate_der.clone())];
    let config = config(verifier.clone())?.with_client_auth_cert(chain, key)?;
    Ok((config, verifier))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

fn config(
    verifier: Arc<Gateway>,
) -> Result<rustls::ConfigBuilder<ClientConfig, rustls::client::WantsClientCert>, Error> {
    Ok(ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier))
}

async fn post(
    address: &str,
    config: ClientConfig,
    path: &str,
    body: Vec<u8>,
    verifier: &Gateway,
) -> Result<Outcome, Error> {
    let client = reqwest::Client::builder()
        .tls_backend_preconfigured(config)
        .timeout(REQUEST_TIMEOUT)
        .build()?;
    let sent = client
        .post(format!("https://{address}{path}"))
        .header("Content-Type", PROTOBUF)
        .body(body)
        .send()
        .await;
    let response = match sent {
        Ok(response) => response,
        Err(_) if verifier.is_wrong_server() => return Err(Error::WrongServer),
        Err(error) => return Err(error.into()),
    };
    let status = response.status().as_u16();
    outcome(status, &response.bytes().await?)
}

/// A certificate, a refusal that another try repeats, or an error (5xx, no code) to try again.
pub fn outcome(status: u16, body: &[u8]) -> Result<Outcome, Error> {
    if (200..300).contains(&status) {
        return Ok(Outcome::Issued(IdentityResponse::decode(body)?));
    }
    let code = IdentityError::decode(body)
        .map(|error| error.code())
        .unwrap_or_default();
    if status >= 500 || code == IdentityErrorCode::Unspecified {
        return Err(Error::Status(status));
    }
    Ok(Outcome::Refused(code))
}

/// SHA-256 of a certificate's SubjectPublicKeyInfo: the form of the token's CA fingerprint.
pub fn spki_sha256(certificate: &[u8]) -> Option<[u8; 32]> {
    let (_, parsed) = X509Certificate::from_der(certificate).ok()?;
    Some(Sha256::digest(parsed.public_key().raw).into())
}

/// Verifies the agent port's chain against the anchor and the fixed server name.
#[derive(Debug)]
pub struct Gateway {
    anchor: Anchor,
    provider: Arc<CryptoProvider>,
    /// Set when the server's chain is not from the anchor or not for the name; not for a clock error.
    wrong_server: AtomicBool,
}

impl Gateway {
    pub fn new(anchor: Anchor) -> Self {
        Self {
            anchor,
            provider: provider(),
            wrong_server: AtomicBool::new(false),
        }
    }

    /// True after a chain from another CA or for another name; a final refusal of the token.
    pub fn is_wrong_server(&self) -> bool {
        self.wrong_server.load(Ordering::SeqCst)
    }

    fn check(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let ca = match &self.anchor {
            Anchor::Ca(ca) => Some(ca.clone()),
            Anchor::Fingerprint(fingerprint) => intermediates
                .iter()
                .find(|certificate| spki_sha256(certificate) == Some(*fingerprint))
                .map(|certificate| certificate.clone().into_owned()),
        };
        let ca = ca.ok_or(rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnknownIssuer,
        ))?;
        let mut roots = RootCertStore::empty();
        roots.add(ca)?;
        let name = ServerName::try_from(SERVER_NAME)
            .map_err(|_| rustls::Error::General("server name".to_owned()))?;
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), self.provider.clone())
            .build()
            .map_err(|error| rustls::Error::General(error.to_string()))?
            .verify_server_cert(end_entity, intermediates, &name, &[], now)
    }
}

impl ServerCertVerifier for Gateway {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let checked = self.check(end_entity, intermediates, now);
        // A validity error (a clock behind or ahead) is tried again; only issuer or name are final.
        if matches!(
            checked,
            Err(rustls::Error::InvalidCertificate(
                CertificateError::UnknownIssuer
                    | CertificateError::NotValidForName
                    | CertificateError::NotValidForNameContext { .. }
            ))
        ) {
            self.wrong_server.store(true, Ordering::SeqCst);
        }
        checked
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls12_signature(message, certificate, signature, algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, certificate, signature, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
