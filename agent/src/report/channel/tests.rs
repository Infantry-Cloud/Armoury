//! The channel's dial target and SNI for each address form, and a failed connect that names its cause.

use rustls::pki_types::ServerName;
use tokio::net::TcpListener;
use tokio_rustls::LazyConfigAcceptor;

use super::{connect, dial, with_causes};
use crate::report::tests::dialable;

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
    let client = tokio::spawn(async move { connect(&address, &identity).await.map(drop) });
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
    let Err(error) = connect(&address, &dialable()?).await else {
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
