//! The channel's dial target and SNI for each address form, a failed connect that names its cause, a
//! proxy's refusal, and the operator's CA bundle (Story 3.4).

use rustls::pki_types::ServerName;
use tokio::net::TcpListener;
use tokio_rustls::LazyConfigAcceptor;

use super::{connect, dial, with_causes};
use crate::{identity::Egress, report::tests::dialable};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn the_sni_is_the_dialled_host_and_a_missing_port_is_443() -> TestResult {
    for (address, sni, target) in [
        (
            "agents.example:8443",
            Some("agents.example"),
            "agents.example:8443",
        ),
        (
            "agents.example",
            Some("agents.example"),
            "agents.example:443",
        ),
        ("1.2.3.4:8443", None, "1.2.3.4:8443"),
        ("[::1]:8443", None, "[::1]:8443"),
        ("[::1]", None, "[::1]:443"),
        ("::1", None, "[::1]:443"),
    ] {
        let (name, dialled) = dial(address)?;
        assert_eq!(dialled, target, "{address}");
        match (&name, sni) {
            (ServerName::DnsName(name), Some(sni)) => assert_eq!(name.as_ref(), sni, "{address}"),
            // rustls sends no SNI for an IP address.
            (ServerName::IpAddress(_), None) => {}
            _ => panic!("{address} gave {name:?}"),
        }
    }
    assert!(dial(":8443").is_err(), "an address without a host");
    Ok(())
}

#[tokio::test]
async fn the_client_hello_names_the_dialled_host() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("localhost:{}", listener.local_addr()?.port());
    let identity = dialable()?;
    let client = tokio::spawn(async move {
        connect(&address, &identity, &Egress::default())
            .await
            .map(drop)
    });
    let (tcp, _) = listener.accept().await?;
    let hello = LazyConfigAcceptor::new(rustls::server::Acceptor::default(), tcp).await?;
    assert_eq!(hello.client_hello().server_name(), Some("localhost"));
    client.abort();
    Ok(())
}

#[tokio::test]
async fn a_failed_connect_names_its_cause() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    drop(listener);
    let Err(error) = connect(&address, &dialable()?, &Egress::default()).await else {
        return Err("a closed port connects".into());
    };
    let reason = error.to_string();
    assert!(reason.contains("refused"), "{reason}");

    // A stream that breaks later: the status names its cause one time.
    let reset = std::io::Error::other("connection reset");
    let status = |text: &str| with_causes(text.to_owned(), Some(&reset));
    assert_eq!(
        status("Unknown error: transport error"),
        "Unknown error: transport error: connection reset"
    );
    assert_eq!(
        status("Unknown error: connection reset"),
        "Unknown error: connection reset"
    );
    Ok(())
}

#[tokio::test]
async fn a_proxy_that_refuses_connect_is_an_error_that_names_its_answer() -> TestResult {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let proxy = crate::identity::Proxy {
        authority: listener.local_addr()?.to_string(),
        authorization: None,
    };
    let answering = tokio::spawn(async move {
        let (mut client, _) = listener.accept().await?;
        let mut head = [0_u8; 1024];
        let read = client.read(&mut head).await?;
        client
            .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
            .await?;
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&head[..read]).into_owned())
    });
    let refused = super::tunnel(&proxy, "agents.example:8443").await;
    let asked = answering.await??;
    assert!(
        asked.starts_with("CONNECT agents.example:8443 HTTP/1.1\r\n"),
        "{asked}"
    );
    let error = refused
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains("407"), "{error}");
    Ok(())
}

/// Connects the gRPC channel to an `h2` port on `localhost` that presents an operator's chain.
async fn connect_to_operator_port(bundle: bool) -> Result<bool, Box<dyn std::error::Error>> {
    use std::sync::Arc;

    use hyper_util::{
        rt::{TokioExecutor, TokioIo},
        server::conn::auto,
        service::TowerToHyperService,
    };
    use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

    let mut root = CertificateParams::default();
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let root_key = KeyPair::generate()?;
    let root_der = CertificateDer::from(root.self_signed(&root_key)?.der().to_vec());
    let leaf_key = KeyPair::generate()?;
    let leaf = CertificateParams::new(vec!["localhost".to_owned()])?
        .signed_by(&leaf_key, &Issuer::from_params(&root, &root_key))?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(leaf.der().to_vec())], key)?;
    config.alpn_protocols = vec![b"h2".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("localhost:{}", listener.local_addr()?.port());
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let Ok(tls) = acceptor.accept(tcp).await else {
                continue;
            };
            let service = TowerToHyperService::new(axum::Router::new());
            tokio::spawn(
                auto::Builder::new(TokioExecutor::new())
                    .serve_connection_with_upgrades(TokioIo::new(tls), service)
                    .into_owned(),
            );
        }
    });
    let egress = Egress {
        proxy: None,
        bundle: bundle.then(|| Arc::from([root_der])),
    };
    Ok(connect(&address, &dialable()?, &egress).await.is_ok())
}

#[tokio::test]
async fn the_grpc_channel_trusts_the_operator_chain_only_with_the_bundle() -> TestResult {
    assert!(connect_to_operator_port(true).await?, "with the bundle");
    assert!(
        !connect_to_operator_port(false).await?,
        "the stored CA alone refuses the operator chain"
    );
    Ok(())
}
