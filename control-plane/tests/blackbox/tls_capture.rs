//! Story 3.1 helper: reads the certificate chain that a TLS server presents, before any trust
//! exists. An agent does the same with the token: it looks for the CA that the token names.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use rustls::{
    DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{
        WebPkiSupportedAlgorithms, aws_lc_rs::default_provider, verify_tls12_signature,
        verify_tls13_signature,
    },
    pki_types::{CertificateDer, ServerName, UnixTime},
};

use super::{
    TestResult,
    agent_port::{http, versions},
};

/// The certificates that the server on `addr` presents, leaf first. The verifier trusts nothing
/// and the request carries no secret.
pub async fn presented_chain(addr: SocketAddr) -> TestResult<Vec<Vec<u8>>> {
    let provider = Arc::new(default_provider());
    let capture = Arc::new(Capture {
        seen: Mutex::new(Vec::new()),
        algorithms: provider.signature_verification_algorithms,
    });
    let config = versions(provider)?
        .dangerous()
        .with_custom_certificate_verifier(capture.clone())
        .with_no_client_auth();
    let url = format!("https://localhost:{}/", addr.port());
    let sent = http(config, "localhost", addr)?.get(url).send().await;
    let seen = capture.seen.lock().map_err(|_| "poisoned")?.clone();
    if seen.is_empty() {
        return Err(format!("the agent port presented no certificate: {sent:?}").into());
    }
    Ok(seen)
}

/// Records the presented chain and accepts it; the handshake signature is still verified.
#[derive(Debug)]
struct Capture {
    seen: Mutex<Vec<Vec<u8>>>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Capture {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mut seen = self
            .seen
            .lock()
            .map_err(|_| rustls::Error::General("poisoned".to_owned()))?;
        *seen = std::iter::once(end_entity)
            .chain(intermediates)
            .map(|certificate| certificate.as_ref().to_vec())
            .collect();
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, certificate, signature, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, certificate, signature, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}
