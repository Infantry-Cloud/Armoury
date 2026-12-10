//! The gRPC channel to the agent port: TCP (through the proxy's `CONNECT` tunnel when one is set),
//! then `rustls` with the stored certificate. The anchor is the stored CA for the port's fixed name,
//! or the operator's CA bundle for the dialled host; the SNI is the dialled host.

use std::{error::Error as StdError, io, sync::Arc, time::Duration};

use hyper_util::rt::TokioIo;
use rustls::pki_types::{InvalidDnsNameError, ServerName};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;
use tonic::transport::{Channel, Endpoint};

use crate::identity::{self, Egress, Identity, Proxy};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// The port of an address that names none, as for enrol and renew (HTTPS).
const DEFAULT_PORT: &str = "443";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the identity: {0}")]
    Identity(#[from] identity::Error),
    #[error("the address names no host: {0}")]
    Address(#[from] InvalidDnsNameError),
    #[error("the channel: {}", with_causes(.0.to_string(), .0.source()))]
    Transport(#[from] tonic::transport::Error),
}

/// The longest answer head of a proxy to `CONNECT`.
const PROXY_HEAD_LIMIT: usize = 8 * 1024;

/// Connects to `address` (`host:port`, or `host` for port 443) with `identity`.
pub async fn connect(
    address: &str,
    identity: &Identity,
    egress: &Egress,
) -> Result<Channel, Error> {
    let (mut config, _) = identity::mutual(identity, egress)?;
    config.alpn_protocols = vec![b"h2".to_vec()];
    let connector = TlsConnector::from(Arc::new(config));
    let (name, target) = dial(address)?;
    // TLS is ours, so the URI scheme only names the HTTP/2 `:scheme`; the target is dialled below.
    let endpoint = Endpoint::from_shared(format!("http://{target}"))?
        .connect_timeout(CONNECT_TIMEOUT)
        .http2_keep_alive_interval(Duration::from_secs(60));
    let proxy = egress.proxy.clone();
    let channel = endpoint
        .connect_with_connector(tower::service_fn(move |_| {
            let (connector, name, target) = (connector.clone(), name.clone(), target.clone());
            let proxy = proxy.clone();
            async move {
                let tcp = match &proxy {
                    Some(proxy) => tunnel(proxy, &target).await?,
                    None => TcpStream::connect(&target).await?,
                };
                // NOTE: without a bundle `identity::mutual` verifies the fixed name; `name` is the SNI.
                let tls = connector.connect(name, tcp).await?;
                Ok::<_, io::Error>(TokioIo::new(tls))
            }
        }))
        .await?;
    Ok(channel)
}

/// A TCP connection to `target` through the `CONNECT` tunnel of `proxy`; TLS runs inside it, so the
/// proxy sees only the target.
async fn tunnel(proxy: &Proxy, target: &str) -> io::Result<TcpStream> {
    let mut tcp = TcpStream::connect(&proxy.authority).await?;
    let mut request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if let Some(authorization) = &proxy.authorization {
        let value = authorization.to_str().map_err(io::Error::other)?;
        request.push_str(&format!("Proxy-Authorization: {value}\r\n"));
    }
    request.push_str("\r\n");
    tcp.write_all(request.as_bytes()).await?;
    // One byte at a time: the tunnel's first TLS bytes must stay unread.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() >= PROXY_HEAD_LIMIT {
            return Err(io::Error::other(
                "the proxy's answer to CONNECT is too long",
            ));
        }
        let mut byte = [0_u8; 1];
        if tcp.read(&mut byte).await? == 0 {
            return Err(io::Error::other("the proxy closed the connection"));
        }
        head.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&head);
    let status = status.lines().next().unwrap_or_default();
    let code = status.split(' ').nth(1).unwrap_or_default();
    if !code.starts_with('2') || code.len() != 3 {
        return Err(io::Error::other(format!(
            "the proxy refused CONNECT {target}: {status}"
        )));
    }
    Ok(tcp)
}

/// The SNI and the `host:port` to dial for `address`. A TLS-passthrough Ingress routes on the SNI,
/// so it is the dialled host, as for enrol and renew; an IP address sends none.
fn dial(address: &str) -> Result<(ServerName<'static>, String), InvalidDnsNameError> {
    let bracketed = address
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'));
    let (host, port) = match bracketed {
        Some((host, port)) => (host, port.strip_prefix(':')),
        None => match address.rsplit_once(':') {
            Some((host, port)) if !host.contains(':') => (host, Some(port)),
            // No colon, or a bare IPv6 address.
            _ => (address, None),
        },
    };
    let name = ServerName::try_from(host.to_owned())?;
    let port = port.filter(|port| !port.is_empty()).unwrap_or(DEFAULT_PORT);
    // Only an IPv6 address holds a colon; it is dialled in brackets.
    let target = match host.contains(':') {
        true => format!("[{host}]:{port}"),
        false => format!("{host}:{port}"),
    };
    Ok((name, target))
}

/// `text` and each cause below it that `text` does not show yet: `tonic` shows only "transport
/// error" for a DNS failure, a refused connection and a TLS error alike.
pub(super) fn with_causes(
    mut text: String,
    mut cause: Option<&(dyn StdError + 'static)>,
) -> String {
    while let Some(error) = cause {
        let shown = error.to_string();
        if !text.contains(&shown) {
            text = format!("{text}: {shown}");
        }
        cause = error.source();
    }
    text
}

#[cfg(test)]
mod tests;
