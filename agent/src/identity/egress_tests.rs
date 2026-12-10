//! Story 3.4 (AC 2, DW-115): a CA bundle anchors the chain for the dialled host; renewal trusts the
//! operator's chain only with the bundle, keeps the stored CA, and tunnels through the proxy.

use std::sync::Arc;

use agent_proto::v1::IdentityResponse;
use prost::Message;
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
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
    Error, Identity,
    client::{self, Anchor, Gateway, Outcome, SERVER_NAME},
    settings::{Egress, Proxy},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WITHIN: Duration = Duration::from_secs(10);

/// An operator root and a leaf for `host` that it signs: (root DER, leaf DER, leaf key).
pub(super) fn operator(host: &str) -> Result<(Vec<u8>, Vec<u8>, KeyPair), rcgen::Error> {
    let mut root = CertificateParams::default();
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    // Its own name, so a client without the bundle finds no issuer (not a bad signature).
    (root.distinguished_name).push(DnType::CommonName, "Operator root");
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
    // A renewal that never dials the proxy fails the test instead of hanging it.
    let (mut tunnel, _) = tokio::time::timeout(WITHIN, proxy.accept()).await??;
    let mut head = vec![0; 4096];
    let read = tokio::time::timeout(WITHIN, tunnel.read(&mut head)).await??;
    let head = String::from_utf8_lossy(&head[..read]).into_owned();
    // The proxy refuses: the renewal fails and is tried again later.
    drop(tunnel);
    assert!(renewing.await?.is_err());
    assert!(
        head.starts_with("CONNECT agents.unresolvable.test:8443 HTTP/1.1\r\n"),
        "{head}"
    );
    // The header name in any case; the base64 value exactly.
    let sent = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.eq_ignore_ascii_case("proxy-authorization")).then(|| value.trim().to_owned())
    });
    assert_eq!(
        sent.as_deref(),
        Some("Basic c2Nhbm5lcjpzM2NyM3Q="),
        "{head}"
    );
    Ok(())
}

/// Renews `identity` at an HTTP/1.1 port on `localhost` that presents the operator's chain and
/// answers with `returned_ca` (none: 403); `None` when the agent refused the chain at the handshake.
async fn renew_at_operator_port(
    bundle: bool,
    identity: Identity,
    returned_ca: Option<Vec<u8>>,
) -> Result<Option<Result<Outcome, Error>>, Box<dyn std::error::Error>> {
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
    let renewing =
        tokio::spawn(async move { client::renew(&address, &egress, &identity, Vec::new()).await });
    let (tcp, _) = tokio::time::timeout(WITHIN, listener.accept()).await??;
    let Ok(mut tls) = acceptor.accept(tcp).await else {
        let refused = renewing.await?;
        assert!(matches!(refused, Err(Error::WrongServer)), "{refused:?}");
        return Ok(None);
    };
    let mut head = vec![0; 4096];
    let read = tls.read(&mut head).await?;
    assert!(String::from_utf8_lossy(&head[..read]).starts_with("POST /agent/v1/renew "));
    let answer = match returned_ca {
        None => b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n".to_vec(),
        Some(ca_der) => {
            let issued = IdentityResponse {
                ca_der,
                ..Default::default()
            };
            let body = issued.encode_to_vec();
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len());
            [head.into_bytes(), body].concat()
        }
    };
    tls.write_all(&answer).await?;
    Ok(Some(renewing.await?))
}

#[tokio::test]
async fn renewal_trusts_the_operator_chain_only_with_the_bundle() -> TestResult {
    let with_bundle = renew_at_operator_port(true, self_signed()?, None).await?;
    assert!(
        matches!(with_bundle, Some(Err(Error::Status(403)))),
        "with the bundle the request reaches the port: {with_bundle:?}"
    );
    let without_bundle = renew_at_operator_port(false, self_signed()?, None).await?;
    assert!(
        without_bundle.is_none(),
        "the stored CA alone refuses the operator chain"
    );
    Ok(())
}

#[tokio::test]
async fn renewal_with_a_bundle_keeps_the_stored_ca() -> TestResult {
    let identity = self_signed()?;
    let same = Some(identity.ca_der.clone());
    let kept = renew_at_operator_port(true, identity, same).await?;
    assert!(matches!(kept, Some(Ok(Outcome::Issued(_)))), "{kept:?}");
    // A server that the bundle trusts returns another CA: the identity Secret must not take it.
    let other = Some(self_signed()?.ca_der);
    let replaced = renew_at_operator_port(true, self_signed()?, other).await?;
    assert!(
        matches!(replaced, Some(Err(Error::WrongCa))),
        "{replaced:?}"
    );
    Ok(())
}
