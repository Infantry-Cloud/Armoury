//! Story 3.4 (AC 2): the renewal that `run` schedules tunnels through the proxy with its credentials
//! and trusts the operator's chain through the CA bundle, as enrolment and the reports do.

use std::sync::Arc;

use rcgen::{CertificateParams, KeyPair, date_time_ymd};
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use serde_json::json;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::watch,
    time::Duration,
};
use tokio_rustls::TlsAcceptor;

use super::{
    Identity, Store,
    egress_tests::operator,
    renewal::renewal_due,
    run,
    settings::{Egress, Proxy, Settings, Transport},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WITHIN: Duration = Duration::from_secs(10);
/// No server listens on port 1, so a renewal that skips the proxy fails instead of reaching one.
const ADDRESS: &str = "localhost:1";
const CREDENTIALS: &str = "Basic c2Nhbm5lcjpzM2NyM3Q=";

/// A stored identity whose certificate expired in 1976 (due by 2000): its renewal is due at the 60 s floor.
fn expired() -> Result<Identity, rcgen::Error> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::new(vec!["agent".to_owned()])?;
    params.not_after = date_time_ymd(1976, 1, 1);
    let certificate = params.self_signed(&key)?.der().to_vec();
    Ok(Identity {
        key_der: key.serialize_der(),
        ca_der: certificate.clone(),
        certificate_der: certificate,
        token_sha256: None,
    })
}

/// A store whose mocked API answers every request with the Secret that holds `identity`.
fn store(identity: &Identity) -> Store {
    let encoded: serde_json::Map<_, _> = super::secret::data(identity)
        .into_iter()
        .map(|(name, bytes)| (name, json!(bytes)))
        .collect();
    let secret = json!({"apiVersion": "v1", "kind": "Secret",
        "metadata": {"name": "credentials"}, "data": encoded})
    .to_string();
    let service = tower::service_fn(move |_: http::Request<kube::client::Body>| {
        let secret = secret.clone();
        async move {
            http::Response::builder()
                .header("content-type", "application/json")
                .body(kube::client::Body::from(secret.into_bytes()))
        }
    });
    Store::new(
        kube::Client::new(service, "agents"),
        "credentials".to_owned(),
    )
}

/// The bytes up to the end of an HTTP head, one at a time so nothing after it is read.
async fn head(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<String> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") && head.len() < 8192 {
        head.push(stream.read_u8().await?);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

#[tokio::test]
async fn the_scheduled_renewal_uses_the_proxy_and_the_bundle() -> TestResult {
    let (root, leaf, leaf_key) = operator("localhost")?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));
    let config = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(leaf)], key)?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let proxy = TcpListener::bind("127.0.0.1:0").await?;
    let identity = expired()?;
    assert_eq!(
        renewal_due(&identity.certificate_der, 946_684_800),
        Some(Duration::ZERO)
    );
    let settings = Settings {
        address: Some(ADDRESS.to_owned()),
        token: None,
        secret: "credentials".to_owned(),
        transport: Transport::Auto,
        egress: Egress {
            proxy: Some(Proxy {
                authority: proxy.local_addr()?.to_string(),
                authorization: Some(CREDENTIALS.parse()?),
            }),
            bundle: Some(Arc::from([CertificateDer::from(root)])),
        },
    };
    let (current, mut published) = watch::channel(None);
    let running = tokio::spawn(run(settings, store(&identity), current));

    // The stored identity is published; its renewal waits the floor, which the test skips.
    tokio::time::timeout(WITHIN, published.wait_for(Option::is_some)).await??;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    tokio::time::resume();

    // The proxy is the port too: it accepts the tunnel, then the TLS handshake with the operator chain.
    let (mut tunnel, _) = tokio::time::timeout(WITHIN, proxy.accept()).await??;
    let connect = tokio::time::timeout(WITHIN, head(&mut tunnel)).await??;
    assert!(
        connect.starts_with(&format!("CONNECT {ADDRESS} HTTP/1.1\r\n")),
        "{connect}"
    );
    let sent = connect.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.eq_ignore_ascii_case("proxy-authorization")).then(|| value.trim().to_owned())
    });
    assert_eq!(sent.as_deref(), Some(CREDENTIALS), "{connect}");
    tunnel
        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
        .await?;
    let mut tls = tokio::time::timeout(WITHIN, acceptor.accept(tunnel))
        .await?
        .map_err(|error| format!("the agent refused the operator chain: {error}"))?;
    let request = tokio::time::timeout(WITHIN, head(&mut tls)).await??;
    assert!(request.starts_with("POST /agent/v1/renew "), "{request}");
    running.abort();
    Ok(())
}
