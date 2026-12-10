//! The agent's calls to the agent port: enrol with the token (the server checked against the token's
//! CA fingerprint, or the operator's CA bundle, first) and renew with the client certificate. Bodies
//! are `proto/agent/v1` messages; with a proxy, each call tunnels through it.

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

use super::{Error, Identity, REQUEST_TIMEOUT, settings::Egress};

/// What the control plane trusts the agent with: a new certificate, or why not.
#[derive(Debug)]
pub enum Outcome {
    Issued(IdentityResponse),
    /// The control plane answered with a refusal; another try with the same input fails again.
    Refused(IdentityErrorCode),
}

/// What the agent trusts: the CA that the token names or the CA it stored at enrolment, each for
/// the port's fixed name; or the operator's CA bundle for the dialled host (Story 3.4).
#[derive(Clone, Debug)]
pub enum Anchor {
    Fingerprint([u8; 32]),
    Ca(CertificateDer<'static>),
    Bundle(Arc<[CertificateDer<'static>]>),
}

/// Sends the token and a CSR, after the server proved its chain; takes the answer only when its CA
/// has the token's fingerprint, so a bundle never replaces the token's CA.
pub async fn enrol(
    address: &str,
    egress: &Egress,
    fingerprint: [u8; 32],
    token: &str,
    csr_der: Vec<u8>,
) -> Result<Outcome, Error> {
    let body = EnrollRequest {
        token: token.to_owned(),
        csr_der,
        ..Default::default()
    };
    let anchor = match &egress.bundle {
        Some(bundle) => Anchor::Bundle(bundle.clone()),
        None => Anchor::Fingerprint(fingerprint),
    };
    let verifier = Arc::new(Gateway::new(anchor));
    let config = config(verifier.clone())?.with_no_client_auth();
    let body = body.encode_to_vec();
    let outcome = post(address, egress, config, ENROLL, body, &verifier).await?;
    keeps_ca(outcome, Some(fingerprint))
}

/// Sends a CSR for a new key over a connection with the current certificate. With a bundle the
/// stored CA does not prove the server, so the answer is taken only when it keeps that CA.
pub async fn renew(
    address: &str,
    egress: &Egress,
    identity: &Identity,
    csr_der: Vec<u8>,
) -> Result<Outcome, Error> {
    let body = RenewRequest {
        csr_der,
        ..Default::default()
    };
    let (config, verifier) = mutual(identity, egress)?;
    let body = body.encode_to_vec();
    let outcome = post(address, egress, config, RENEW, body, &verifier).await?;
    if egress.bundle.is_none() {
        return Ok(outcome);
    }
    keeps_ca(outcome, spki_sha256(&identity.ca_der))
}

/// `outcome`, unless it issues under a CA whose key is not `expected` (the SPKI hash).
fn keeps_ca(outcome: Outcome, expected: Option<[u8; 32]>) -> Result<Outcome, Error> {
    match &outcome {
        Outcome::Issued(issued)
            if expected.is_none() || spki_sha256(&issued.ca_der) != expected =>
        {
            Err(Error::WrongCa)
        }
        _ => Ok(outcome),
    }
}

/// The client configuration with the stored certificate, trusting the operator's bundle when set,
/// else only the stored CA; both report transports use it too.
pub fn mutual(identity: &Identity, egress: &Egress) -> Result<(ClientConfig, Arc<Gateway>), Error> {
    let anchor = match &egress.bundle {
        Some(bundle) => Anchor::Bundle(bundle.clone()),
        None => Anchor::Ca(CertificateDer::from(identity.ca_der.clone())),
    };
    let verifier = Arc::new(Gateway::new(anchor));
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

/// An HTTPS client with `config` that dials through the proxy of `egress`, or directly; never
/// through the environment's proxy variables.
pub fn http_client(config: ClientConfig, egress: &Egress) -> Result<reqwest::ClientBuilder, Error> {
    let builder = reqwest::Client::builder().tls_backend_preconfigured(config);
    let Some(proxy) = &egress.proxy else {
        return Ok(builder.no_proxy());
    };
    let mut tunnel = reqwest::Proxy::all(format!("http://{}", proxy.authority))?;
    if let Some(authorization) = &proxy.authorization {
        tunnel = tunnel.custom_http_auth(authorization.clone());
    }
    Ok(builder.proxy(tunnel))
}

async fn post(
    address: &str,
    egress: &Egress,
    config: ClientConfig,
    path: &str,
    body: Vec<u8>,
    verifier: &Gateway,
) -> Result<Outcome, Error> {
    let client = http_client(config, egress)?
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

/// Verifies the agent port's chain against the anchor and its server name.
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
        dialled: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let unknown = rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer);
        let built_in = ServerName::try_from(SERVER_NAME)
            .map_err(|_| rustls::Error::General("server name".to_owned()))?;
        let (anchors, name) = match &self.anchor {
            Anchor::Ca(ca) => (vec![ca.clone()], &built_in),
            Anchor::Fingerprint(fingerprint) => {
                let ca = (intermediates.iter())
                    .find(|certificate| spki_sha256(certificate) == Some(*fingerprint))
                    .ok_or(unknown)?;
                (vec![ca.clone().into_owned()], &built_in)
            }
            // The operator's certificate names the host that agents dial, not the fixed name.
            Anchor::Bundle(bundle) => (bundle.to_vec(), dialled),
        };
        let mut roots = RootCertStore::empty();
        for anchor in anchors {
            roots.add(anchor)?;
        }
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), self.provider.clone())
            .build()
            .map_err(|error| rustls::Error::General(error.to_string()))?
            .verify_server_cert(end_entity, intermediates, name, &[], now)
    }
}

impl ServerCertVerifier for Gateway {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let checked = self.check(end_entity, intermediates, server_name, now);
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
