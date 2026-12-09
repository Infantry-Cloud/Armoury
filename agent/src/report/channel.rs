//! The gRPC channel to the agent port: TCP, then `rustls` with the stored certificate and the stored
//! CA as the only anchor, checked against the port's fixed server name, never the dialled address.

use std::{sync::Arc, time::Duration};

use agent_proto::port::SERVER_NAME;
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tonic::transport::{Channel, Endpoint};

use crate::identity::{self, Identity};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the identity: {0}")]
    Identity(#[from] identity::Error),
    #[error("the channel: {0}")]
    Transport(#[from] tonic::transport::Error),
}

/// Connects to `address` (`host:port`) with `identity`.
pub async fn connect(address: &str, identity: &Identity) -> Result<Channel, Error> {
    let (mut config, _) = identity::mutual(identity)?;
    config.alpn_protocols = vec![b"h2".to_vec()];
    let connector = TlsConnector::from(Arc::new(config));
    let target = address.to_owned();
    // TLS is ours, so the URI scheme only names the HTTP/2 `:scheme`; the address is dialled below.
    let endpoint = Endpoint::from_shared(format!("http://{address}"))?
        .connect_timeout(CONNECT_TIMEOUT)
        .http2_keep_alive_interval(Duration::from_secs(60));
    let channel = endpoint
        .connect_with_connector(tower::service_fn(move |_| {
            let (connector, target) = (connector.clone(), target.clone());
            async move {
                let name = ServerName::try_from(SERVER_NAME)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                let tcp = TcpStream::connect(&target).await?;
                let tls = connector.connect(name, tcp).await?;
                Ok::<_, std::io::Error>(TokioIo::new(tls))
            }
        }))
        .await?;
    Ok(channel)
}
