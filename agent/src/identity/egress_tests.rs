//! Story 3.4 (AC 2, DW-115): a CA bundle anchors the chain for the dialled host, renewal trusts the
//! operator's chain only with the bundle, and renewal tunnels through the proxy with its credentials.

use std::sync::Arc;

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::{
    ServerConfig,
    client::danger::ServerCertVerifier,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::Duration,
};
use tokio_rustls::TlsAcceptor;

use super::{
    Identity,
    client::{self, Anchor, Gateway, SERVER_NAME},
    settings::{Egress, Proxy},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// An operator root and a leaf for `host` that it signs: (root DER, leaf DER, leaf key).
fn operator(host: &str) -> Result<(Vec<u8>, Vec<u8>, KeyPair), rcgen::Error> {
    let mut root = CertificateParams::default();
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let root_key = KeyPair::generate()?;
    let root_der = root.self_signed(&root_key)?.der().to_vec();
    let issuer = Issuer::from_params(&root, &root_key);
    let leaf_key = KeyPair::generate()?;
    let leaf = CertificateParams::new(vec![host.to_owned()])?.signed_by(&leaf_key, &issuer)?;
    Ok((root_der, leaf.der().to_vec(), leaf_key))
}

/// An identity whose stored CA is its own self-signed certificate, so only a bundle can anchor
/// an operator chain.
fn self_signed() -> Result<Identity, rcgen::Error> {
    let key = KeyPair::generate()?;
    let certificate = CertificateParams::new(vec!["agent".to_owned()])?.self_signed(&key)?;
    Ok(Identity {
        key_der: key.serialize_der(),
        certificate_der: certificate.der().to_vec(),
        ca_der: certificate.der().to_vec(),
        token_sha256: None,
    })
}

#[test]
fn a_bundle_anchors_the_chain_for_the_dialled_host_only() -> TestResult {
    let (root, leaf, _) = operator("agents.corp.example")?;
    let check = |dialled: &str| -> Result<(bool, bool), Box<dyn std::error::Error>> {
        let gateway = Gateway::new(Anchor::Bundle(Arc::new([CertificateDer::from(
            root.clone(),
        )])));
        let name = ServerName::try_from(dialled.to_owned())?;
        let leaf = CertificateDer::from(leaf.clone());
        let verified = gateway.verify_server_cert(&leaf, &[], &name, &[], UnixTime::now());
        Ok((verified.is_ok(), gateway.is_wrong_server()))
    };
    assert_eq!(check("agents.corp.example")?, (true, false));
    assert_eq!(check(SERVER_NAME)?, (false, true), "not the built-in name");
    assert_eq!(check("other.corp.example")?, (false, true));
    Ok(())
}

#[tokio::test]
async fn renewal_tunnels_through_the_proxy_with_its_credentials() -> TestResult {
    let proxy = TcpListener::bind("127.0.0.1:0").await?;
    let egress = Egress {
        proxy: Some(Proxy {
            authority: proxy.local_addr()?.to_string(),
            authorization: Some("Basic c2Nhbm5lcjpzM2NyM3Q=".parse()?),
        }),
        bundle: None,
    };
    let identity = self_signed()?;
    let renewing = tokio::spawn(async move {
        client::renew(
            "agents.unresolvable.test:8443",
            &egress,
            &identity,
            Vec::new(),
        )
        .await
    });
    let (mut tunnel, _) = proxy.accept().await?;
    let mut head = vec![0; 4096];
    let read = tunnel.read(&mut head).await?;
    let head = String::from_utf8_lossy(&head[..read]).to_lowercase();
    // The proxy refuses: the renewal fails and is tried again later.
    drop(tunnel);
    assert!(renewing.await?.is_err());
    assert!(
        head.starts_with("connect agents.unresolvable.test:8443 http/1.1\r\n"),
        "{head}"
    );
    assert!(
        head.contains("proxy-authorization: basic c2nhbm5lcjpzm2nym3q="),
        "{head}"
    );
    Ok(())
}

/// Renews at an HTTP/1.1 port on `localhost` that presents the operator's chain and answers 403;
/// true when the port's handshake completed, so the agent trusted the chain.
async fn renew_at_operator_port(bundle: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let (root, leaf, key) = operator("localhost")?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let config = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(leaf)], key)?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("localhost:{}", listener.local_addr()?.port());
    let egress = Egress {
        proxy: None,
        bundle: bundle.then(|| Arc::from([CertificateDer::from(root)])),
    };
    let identity = self_signed()?;
    let renewing =
        tokio::spawn(async move { client::renew(&address, &egress, &identity, Vec::new()).await });
    let (tcp, _) = tokio::time::timeout(Duration::from_secs(10), listener.accept()).await??;
    let Ok(mut tls) = acceptor.accept(tcp).await else {
        assert!(renewing.await?.is_err());
        return Ok(false);
    };
    let mut head = vec![0; 4096];
    let read = tls.read(&mut head).await?;
    assert!(String::from_utf8_lossy(&head[..read]).starts_with("POST /agent/v1/renew "));
    tls.write_all(b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n")
        .await?;
    drop(renewing.await?);
    Ok(true)
}

#[tokio::test]
async fn renewal_trusts_the_operator_chain_only_with_the_bundle() -> TestResult {
    assert!(renew_at_operator_port(true).await?, "with the bundle");
    assert!(
        !renew_at_operator_port(false).await?,
        "the stored CA alone refuses the operator chain"
    );
    Ok(())
}
