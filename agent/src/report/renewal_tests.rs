//! Story 3.2 (AC 3, T7): a renewed identity opens a new report stream with the new certificate.

use std::{sync::Arc, time::Duration};

use agent_proto::port::SERVER_NAME;
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::{
    RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    server::WebPkiClientVerifier,
};
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tokio_rustls::{TlsAcceptor, server::TlsStream};

use super::{
    FIRST_RETRY, run,
    tests::{answered, grpc_to, pod, set},
};
use crate::identity::Identity;

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Long enough for a loaded runner.
const WITHIN: Duration = Duration::from_secs(10);
/// The reporter reconnects at once after a renewal: sooner than the shortest jittered first retry.
const AT_ONCE: Duration = Duration::from_secs(2);

/// A test CA, which signs the agent port's certificate and each agent certificate.
pub(super) struct Ca {
    params: CertificateParams,
    key: KeyPair,
    pub(super) der: Vec<u8>,
}

impl Ca {
    pub(super) fn new() -> TestResult<Self> {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let key = KeyPair::generate()?;
        let der = params.self_signed(&key)?.der().to_vec();
        Ok(Self { params, key, der })
    }

    /// A key and a certificate for `name`, signed by this CA.
    pub(super) fn leaf(&self, name: &str) -> TestResult<(KeyPair, Vec<u8>)> {
        let key = KeyPair::generate()?;
        let issuer = Issuer::from_params(&self.params, &self.key);
        let certificate =
            CertificateParams::new(vec![name.to_owned()])?.signed_by(&key, &issuer)?;
        Ok((key, certificate.der().to_vec()))
    }

    pub(super) fn identity(&self, name: &str) -> TestResult<Identity> {
        let (key, certificate_der) = self.leaf(name)?;
        Ok(Identity {
            key_der: key.serialize_der(),
            certificate_der,
            ca_der: self.der.clone(),
            token_sha256: None,
        })
    }

    /// An agent port that requires a client certificate of this CA.
    fn acceptor(&self) -> TestResult<TlsAcceptor> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(self.der.clone()))?;
        let clients =
            WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                .build()?;
        let (key, certificate) = self.leaf(SERVER_NAME)?;
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let mut config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_client_cert_verifier(clients)
            .with_single_cert(vec![CertificateDer::from(certificate)], key)?;
        config.alpn_protocols = vec![b"h2".to_vec()];
        Ok(TlsAcceptor::from(Arc::new(config)))
    }
}

/// The client certificate of the next connection `within`, and the connection, which stays open while held.
async fn next_stream(
    listener: &TcpListener,
    acceptor: &TlsAcceptor,
    within: Duration,
) -> TestResult<(Vec<u8>, TlsStream<TcpStream>)> {
    let (tcp, _) = tokio::time::timeout(within, listener.accept()).await??;
    let tls = tokio::time::timeout(within, acceptor.accept(tcp)).await??;
    let certificate = tls
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|chain| chain.first());
    let certificate = certificate.ok_or("no client certificate")?.to_vec();
    Ok((certificate, tls))
}

#[tokio::test]
async fn a_renewed_identity_opens_a_new_stream_with_its_certificate() -> TestResult {
    let ca = Ca::new()?;
    let acceptor = ca.acceptor()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    let (first, renewed) = (ca.identity("agent-1")?, ca.identity("agent-2")?);
    let (identity_sender, identity) = watch::channel(Some(first.clone()));
    let (_running_sender, running) = watch::channel(set(&[pod("a", "web:1")]));
    let reporter = tokio::spawn(run(grpc_to(address), identity, running, answered()));

    let (presented, mut open) = next_stream(&listener, &acceptor, WITHIN).await?;
    assert!(presented == first.certificate_der, "the first stream");
    let mut rest = Vec::new();
    let read = tokio::time::timeout(Duration::from_millis(500), open.read_to_end(&mut rest)).await;
    assert!(
        read.is_err(),
        "the control: the first connection is open before the renewal"
    );
    identity_sender.send_replace(Some(renewed.clone()));
    assert!(AT_ONCE < FIRST_RETRY / 2);
    let (presented, _reopened) = next_stream(&listener, &acceptor, AT_ONCE).await?;
    assert!(
        presented == renewed.certificate_der,
        "the stream after the renewal presents the renewed certificate"
    );
    // The connection of the earlier certificate closes: one live stream per agent.
    let closed = tokio::time::timeout(WITHIN, open.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "the first connection stays open");
    reporter.abort();
    Ok(())
}
