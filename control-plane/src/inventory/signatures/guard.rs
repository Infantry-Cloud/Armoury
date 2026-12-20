//! The loopback CONNECT proxy of one cosign call (O8, DW-185): it tunnels the registry's blob hosts
//! (GHCR and Docker Hub redirect blobs to another host) and refuses Sigstore's public hosts.

use std::{
    io,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};

/// Every host of the public-good Sigstore instance (Fulcio, Rekor, CT log, TSA, TUF repository).
const SIGSTORE_DOMAIN: &str = "sigstore.dev";
/// A CONNECT request head is one line and a few headers.
const HEAD_LIMIT: usize = 8 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const REFUSED: &[u8] = b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const OPENED: &[u8] = b"HTTP/1.1 200 Connection established\r\n\r\n";

/// The running proxy; dropping it stops the proxy and every tunnel it opened.
pub struct Guard {
    url: String,
    task: JoinHandle<()>,
    /// The hosts it refused or could not reach since the last `take_failure`.
    failures: Failures,
}

type Failures = Arc<Mutex<Vec<String>>>;

impl Guard {
    /// Listens on a free loopback port; `refused` holds the trusted root's own service hosts.
    pub async fn start(refused: Vec<String>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let url = format!("http://{}", listener.local_addr()?);
        let failures = Failures::default();
        let task = tokio::spawn(serve(listener, refused, Arc::clone(&failures)));
        Ok(Self {
            url,
            task,
            failures,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// The first host refused or not reached since the last call: cosign can turn a failed blob
    /// read into "no signatures found" (DW-185), so the check must not trust that verdict.
    pub fn take_failure(&self) -> Option<String> {
        let mut failures = self.failures.lock().ok()?;
        let first = failures.first().cloned();
        failures.clear();
        first
    }
}

fn note(failures: &Failures, host: &str) {
    if let Ok(mut failures) = failures.lock() {
        failures.push(host.to_owned());
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The hosts of the Fulcio, Rekor, CT log and TSA URLs that a trusted root names.
pub fn service_hosts(trusted_root: &str) -> Vec<String> {
    let Ok(root) = serde_json::from_str::<Value>(trusted_root) else {
        return Vec::new();
    };
    let mut hosts: Vec<String> = [
        "tlogs",
        "ctlogs",
        "certificateAuthorities",
        "timestampAuthorities",
    ]
    .iter()
    .filter_map(|list| root[list].as_array())
    .flatten()
    .filter_map(|entry| entry["baseUrl"].as_str().or(entry["uri"].as_str()))
    .filter_map(url_host)
    .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

fn url_host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next()?;
    let (host, _) = split_port(authority);
    (!host.is_empty()).then(|| normal(host))
}

/// True for a public Sigstore host or a service host of the trusted root.
pub fn is_refused(host: &str, refused: &[String]) -> bool {
    let host = normal(host);
    let sigstore = host == SIGSTORE_DOMAIN || host.ends_with(&format!(".{SIGSTORE_DOMAIN}"));
    sigstore || refused.contains(&host)
}

fn normal(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// `host:port` or `[v6]:port`; a missing port is 443.
fn split_port(authority: &str) -> (&str, u16) {
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, port) = rest.split_once(']').unwrap_or((rest, ""));
        let port = port.strip_prefix(':').and_then(|port| port.parse().ok());
        return (host, port.unwrap_or(443));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().unwrap_or(443)),
        None => (authority, 443),
    }
}

async fn serve(listener: TcpListener, refused: Vec<String>, failures: Failures) {
    // NOTE: the set aborts every open tunnel when the accept loop is aborted.
    let mut tunnels = JoinSet::new();
    while let Ok((client, _)) = listener.accept().await {
        let (refused, failures) = (refused.clone(), Arc::clone(&failures));
        tunnels.spawn(async move {
            if let Err(error) = tunnel(client, &refused, &failures).await {
                tracing::debug!(%error, "a cosign proxy tunnel ended with an error");
            }
        });
        while tunnels.try_join_next().is_some() {}
    }
}

/// Answers one CONNECT: 403 for a refused host or another method, else a byte tunnel.
async fn tunnel(mut client: TcpStream, refused: &[String], failures: &Failures) -> io::Result<()> {
    let head = read_head(&mut client).await?;
    let line = head.lines().next().unwrap_or_default();
    let target = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["CONNECT", authority, _] => Some(*authority),
        _ => None,
    };
    let Some(authority) = target else {
        // NOTE: only the host: a blob redirect URL carries a signed query.
        let host = line.split_whitespace().nth(1).and_then(url_host);
        let host = host.unwrap_or_else(|| "an unreadable request".to_owned());
        tracing::warn!(
            host,
            "the cosign proxy refused a request that is not CONNECT"
        );
        note(failures, &host);
        return client.write_all(REFUSED).await;
    };
    let (host, port) = split_port(authority);
    if is_refused(host, refused) {
        tracing::warn!(host, "the cosign proxy refused a Sigstore host");
        note(failures, host);
        return client.write_all(REFUSED).await;
    }
    let connect = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((host, port)));
    let mut upstream = match connect.await {
        Ok(Ok(upstream)) => upstream,
        Ok(Err(_)) | Err(_) => {
            note(failures, host);
            return client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                .await;
        }
    };
    client.write_all(OPENED).await?;
    tokio::io::copy_bidirectional(&mut client, &mut upstream).await?;
    Ok(())
}

/// The request head up to its blank line; a client sends nothing more before the 200.
async fn read_head(client: &mut TcpStream) -> io::Result<String> {
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() >= HEAD_LIMIT || client.read(&mut byte).await? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "no request head",
            ));
        }
        head.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ask(guard: &Guard, request: &str) -> io::Result<(String, TcpStream)> {
        let address = guard.url().trim_start_matches("http://").to_owned();
        let mut stream = TcpStream::connect(address).await?;
        stream.write_all(request.as_bytes()).await?;
        let mut answer = Vec::new();
        let mut byte = [0_u8; 1];
        while !answer.ends_with(b"\r\n\r\n") && stream.read(&mut byte).await? == 1 {
            answer.push(byte[0]);
        }
        Ok((String::from_utf8_lossy(&answer).into_owned(), stream))
    }

    #[tokio::test]
    async fn sigstore_hosts_and_other_methods_are_refused() -> io::Result<()> {
        let guard = Guard::start(vec!["rekor.example.org".to_owned()]).await?;
        for request in [
            "CONNECT tuf-repo-cdn.sigstore.dev:443 HTTP/1.1\r\n\r\n",
            "CONNECT Fulcio.Sigstore.Dev.:443 HTTP/1.1\r\nHost: x\r\n\r\n",
            "CONNECT rekor.example.org:443 HTTP/1.1\r\n\r\n",
            "GET http://rekor.sigstore.dev/api/v1/log HTTP/1.1\r\n\r\n",
        ] {
            let (answer, _) = ask(&guard, request).await?;
            assert!(answer.starts_with("HTTP/1.1 403"), "{request}: {answer}");
            assert!(guard.take_failure().is_some(), "{request}");
        }
        assert_eq!(guard.take_failure(), None);
        Ok(())
    }

    #[tokio::test]
    async fn another_host_is_tunnelled_and_the_tunnel_ends_with_the_guard() -> io::Result<()> {
        let upstream = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = upstream.local_addr()?.port();
        let echo = tokio::spawn(async move {
            let (mut socket, _) = upstream.accept().await?;
            let mut word = [0_u8; 4];
            socket.read_exact(&mut word).await?;
            socket.write_all(&word).await?;
            io::Result::Ok(())
        });
        let guard = Guard::start(Vec::new()).await?;
        let request = format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n");
        let (answer, mut stream) = ask(&guard, &request).await?;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        stream.write_all(b"blob").await?;
        let mut word = [0_u8; 4];
        stream.read_exact(&mut word).await?;
        assert_eq!(&word, b"blob");
        echo.await.map_err(io::Error::other)??;
        assert_eq!(guard.take_failure(), None);
        let unreachable = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let closed = unreachable.local_addr()?.port();
        drop(unreachable);
        let request = format!("CONNECT 127.0.0.1:{closed} HTTP/1.1\r\n\r\n");
        let (answer, _) = ask(&guard, &request).await?;
        assert!(answer.starts_with("HTTP/1.1 502"), "{answer}");
        assert_eq!(guard.take_failure().as_deref(), Some("127.0.0.1"));
        let address = guard.url().trim_start_matches("http://").to_owned();
        drop(guard);
        // The listener closes on the runtime after the drop: poll, with a bound, for the refusal.
        let mut refused = false;
        for _ in 0..250 {
            if TcpStream::connect(&address).await.is_err() {
                refused = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(refused, "the guard outlived its call");
        Ok(())
    }

    #[test]
    fn the_trusted_root_names_its_service_hosts() {
        let hosts = service_hosts(super::super::BUILT_IN_ROOT);
        for host in [
            "rekor.sigstore.dev",
            "fulcio.sigstore.dev",
            "timestamp.sigstore.dev",
        ] {
            assert!(hosts.iter().any(|each| each == host), "{hosts:?}");
        }
        let private = r#"{"tlogs":[{"baseUrl":"https://rekor.corp.example:8443/x"}]}"#;
        assert_eq!(service_hosts(private), ["rekor.corp.example"]);
        assert!(is_refused("REKOR.corp.example", &service_hosts(private)));
        assert!(!is_refused(
            "pkg-containers.githubusercontent.com",
            &service_hosts(private)
        ));
        assert!(!is_refused("notsigstore.dev", &[]));
    }
}
