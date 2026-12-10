//! Raw TLS connections to the agent port for the tests of its limits: a connection that sends
//! nothing yet, and a `POST` whose body arrives one byte a second.

use std::{sync::Arc, time::Duration};

use rustls::pki_types::ServerName;
use tokio::{io::AsyncWriteExt, net::TcpStream};
use tokio_rustls::{TlsConnector, client::TlsStream};

use super::{TestResult, agent_identity::AgentKey, agent_port::Trust, clusters::Plane};

/// The read side of a trickled request, and the task that sends its body.
pub type Trickled = (
    tokio::io::ReadHalf<TlsStream<TcpStream>>,
    tokio::task::JoinHandle<()>,
);

/// A TLS connection to the agent port offering `alpn`, with `identity` if any; it sends nothing yet.
pub async fn tls(
    plane: &Plane,
    trust: &Trust,
    identity: Option<(&[u8], &AgentKey)>,
    alpn: &[u8],
) -> TestResult<TlsStream<TcpStream>> {
    let mut config = plane.port.strict(trust, identity)?;
    config.alpn_protocols = vec![alpn.to_vec()];
    let tcp = TcpStream::connect(plane.port.addr).await?;
    let name = ServerName::try_from(trust.server_name.clone())?;
    Ok(TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await?)
}

/// The head of a protobuf `POST` to `path` that announces a body of `length` bytes.
pub fn post_head(trust: &Trust, path: &str, length: usize) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-protobuf\r\nContent-Length: {length}\r\n\r\n",
        trust.server_name
    )
}

/// A `POST` to `path` that announces `length` bytes and sends one a second.
pub async fn trickled(
    plane: &Plane,
    trust: &Trust,
    identity: Option<(&[u8], &AgentKey)>,
    path: &str,
    length: usize,
) -> TestResult<Trickled> {
    let connection = tls(plane, trust, identity, b"http/1.1").await?;
    let (read, mut write) = tokio::io::split(connection);
    write
        .write_all(post_head(trust, path, length).as_bytes())
        .await?;
    let trickle = tokio::spawn(async move {
        for _ in 0..length.min(1000) {
            if write.write_all(b"x").await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    Ok((read, trickle))
}
