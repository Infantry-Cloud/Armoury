//! The agent port: TLS ends here with `rustls`, so the control plane reads the client certificate.
//! A certificate is optional at the handshake (enrol has none); a refused cluster's connection ends.
//! One connection serves HTTP/1.1 (enrol, renew) and HTTP/2 (the gRPC report stream).

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{Extension, Router};
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
    service::TowerToHyperService,
};
use rustls::{
    RootCertStore, ServerConfig,
    crypto::CryptoProvider,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    server::{ClientHello, ResolvesServerCert, WebPkiClientVerifier},
    sign::CertifiedKey,
};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use super::{
    Error, Gateway,
    authority::{self, Authority, SERVER_LIFETIME},
    enrol::{self, Peer},
    report, store,
};

/// A client that does not finish its handshake in this time is dropped.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// A connection needs no certificate, so one that sends no request headers in this time is dropped.
const HEADER_TIMEOUT: Duration = Duration::from_secs(30);
/// HTTP/2 pings on a report connection; a peer that answers none in the timeout is dropped.
const PING_INTERVAL: Duration = Duration::from_secs(60);
const PING_TIMEOUT: Duration = Duration::from_secs(20);
/// How long the port waits before it tries to open the CA again (the database may be starting).
const AUTHORITY_RETRY: Duration = Duration::from_secs(5);
/// A failed accept (for example no file descriptors left) waits this long, so the loop never spins.
const ACCEPT_RETRY: Duration = Duration::from_millis(500);

/// The bound agent port; it accepts once the CA is open.
#[derive(Debug)]
pub struct AgentPort {
    listener: TcpListener,
}

impl AgentPort {
    /// Binds `ARMOURY_AGENT_LISTEN_ADDR`, so a taken port refuses the start.
    pub async fn bind(gateway: &Gateway) -> Result<Self, Error> {
        let listener = TcpListener::bind(gateway.config.listen).await?;
        Ok(Self { listener })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, Error> {
        Ok(self.listener.local_addr()?)
    }

    /// Serves until the process ends; each connection runs in its own task.
    pub async fn serve(self, gateway: Gateway) {
        let authority = loop {
            match gateway.authority().await {
                Ok(authority) => break authority,
                Err(error) => {
                    tracing::warn!(%error, "the agent CA is not open yet; trying again");
                    tokio::time::sleep(AUTHORITY_RETRY).await;
                }
            }
        };
        let acceptor = match server_config(authority) {
            Ok(config) => TlsAcceptor::from(Arc::new(config)),
            Err(error) => {
                tracing::error!(%error, "the agent port has no TLS configuration; it accepts no agent");
                return;
            }
        };
        tracing::info!(addr = ?self.listener.local_addr().ok(), "agent port accepting agents");
        let reports = format!(
            "/{}/{{*method}}",
            agent_proto::v1::agent_reports_server::SERVICE_NAME
        );
        // `enrol::routes` puts its request deadline on its own routes only, so a stream is not cut.
        let routes = enrol::routes(gateway.clone())
            .route_service(&reports, report::service(gateway.clone()));
        loop {
            match self.listener.accept().await {
                Ok((stream, remote)) => {
                    let routes = routes.clone();
                    tokio::spawn(connection(
                        acceptor.clone(),
                        stream,
                        remote,
                        gateway.clone(),
                        routes,
                    ));
                }
                Err(error) => {
                    tracing::warn!(%error, "accepting an agent connection failed");
                    tokio::time::sleep(ACCEPT_RETRY).await;
                }
            }
        }
    }
}

/// One agent connection: the handshake, the revocation check, then HTTP/1.1 or HTTP/2 until it closes.
async fn connection(
    acceptor: TlsAcceptor,
    stream: TcpStream,
    remote: SocketAddr,
    gateway: Gateway,
    routes: Router,
) {
    let tls = match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
        Ok(Ok(tls)) => tls,
        Ok(Err(error)) => {
            tracing::debug!(%remote, %error, "an agent handshake failed");
            return;
        }
        Err(_) => return,
    };
    let presented = tls.get_ref().1.peer_certificates().and_then(<[_]>::first);
    let expires = presented.and_then(|certificate| authority::not_after_of(certificate));
    let peer = match presented.map(|certificate| authority::cluster_of(certificate)) {
        None => Peer(None),
        Some(Some((cluster, generation))) if admitted(&gateway, cluster, generation).await => {
            Peer(Some((cluster, generation)))
        }
        Some(identity) => {
            tracing::info!(%remote, ?identity, "an agent certificate was refused at the handshake");
            return;
        }
    };
    let service = TowerToHyperService::new(routes.layer(Extension(peer)));
    let mut builder = auto::Builder::new(TokioExecutor::new());
    // Without a certificate only enrol is open: HTTP/1.1, whose header timeout ends an idle client.
    if peer.0.is_none() {
        builder = builder.http1_only();
    }
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_TIMEOUT);
    builder
        .http2()
        .timer(TokioTimer::new())
        .keep_alive_interval(PING_INTERVAL)
        .keep_alive_timeout(PING_TIMEOUT);
    let served = builder.serve_connection(TokioIo::new(tls), service);
    // A certificate holds its connection only until it expires; the handshake checked it once.
    let served = match expires.map(seconds_until) {
        Some(left) => match tokio::time::timeout(left, served).await {
            Ok(served) => served,
            Err(_) => {
                tracing::info!(%remote, "an agent connection ended at its certificate's expiry");
                return;
            }
        },
        None => served.await,
    };
    if let Err(error) = served {
        tracing::debug!(%remote, %error, "an agent connection ended with an error");
    }
}

/// The time from now to `unix_seconds`; zero when it has passed.
fn seconds_until(unix_seconds: i64) -> Duration {
    let left = unix_seconds.saturating_sub(jiff::Timestamp::now().as_second());
    Duration::from_secs(u64::try_from(left).unwrap_or(0))
}

async fn admitted(gateway: &Gateway, cluster: uuid::Uuid, generation: i64) -> bool {
    let checked = async {
        let mut sql = gateway.pool.acquire().await?;
        store::admitted(&mut sql, cluster, generation).await
    };
    checked.await.unwrap_or_else(|error| {
        tracing::warn!(%error, "the revocation check failed; the connection is refused");
        false
    })
}

/// Client certificates from the CA are verified when present; the server presents its chain.
fn server_config(authority: Arc<Authority>) -> Result<ServerConfig, Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut roots = RootCertStore::empty();
    roots.add(authority.ca_der().clone())?;
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .allow_unauthenticated()
        .build()
        .map_err(|error| rustls::Error::General(error.to_string()))?;
    let resolver = ServerCertificate::new(authority, provider.clone())?;
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_client_cert_verifier(verifier)
        .with_cert_resolver(Arc::new(resolver));
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

/// The server certificate, issued in memory and again at half its lifetime.
#[derive(Debug)]
struct ServerCertificate {
    authority: Arc<Authority>,
    provider: Arc<CryptoProvider>,
    /// The certificate and when it is due again, in Unix seconds.
    current: Mutex<(Arc<CertifiedKey>, i64)>,
}

impl ServerCertificate {
    fn new(authority: Arc<Authority>, provider: Arc<CryptoProvider>) -> Result<Self, Error> {
        let current = issue(&authority, &provider)?;
        Ok(Self {
            authority,
            provider,
            current: Mutex::new(current),
        })
    }

    /// The certificate at `now` (Unix seconds), issued again when it is due.
    fn at(&self, now: i64) -> Option<Arc<CertifiedKey>> {
        let mut current = self.current.lock().ok()?;
        if now >= current.1 {
            match issue(&self.authority, &self.provider) {
                Ok(renewed) => *current = renewed,
                Err(error) => {
                    tracing::error!(%error, "re-issuing the agent port certificate failed")
                }
            }
        }
        Some(current.0.clone())
    }
}

impl ResolvesServerCert for ServerCertificate {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        self.at(jiff::Timestamp::now().as_second())
    }
}

fn issue(
    authority: &Authority,
    provider: &CryptoProvider,
) -> Result<(Arc<CertifiedKey>, i64), Error> {
    let (issued, key) = authority.issue_server()?;
    let due = reissue_at(issued.not_after);
    let chain = vec![CertificateDer::from(issued.der), authority.ca_der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key));
    Ok((Arc::new(CertifiedKey::from_der(chain, key, provider)?), due))
}

/// When the server certificate is issued again: at half its lifetime, in Unix seconds.
fn reissue_at(not_after: i64) -> i64 {
    not_after - i64::try_from(SERVER_LIFETIME.as_secs() / 2).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_ends_at_its_certificate_expiry_and_an_expired_one_at_once() {
        let now = jiff::Timestamp::now().as_second();
        assert_eq!(seconds_until(now - 60), Duration::ZERO);
        let left = seconds_until(now + 3_600);
        assert!(left > Duration::from_secs(3_590) && left <= Duration::from_secs(3_600));
    }

    #[test]
    fn the_server_certificate_is_issued_again_at_half_its_lifetime() {
        let not_after = 1_000_000_000;
        let half = i64::try_from(SERVER_LIFETIME.as_secs() / 2).unwrap_or(0);
        assert!(half > 0);
        assert_eq!(reissue_at(not_after), not_after - half);
        assert!(reissue_at(not_after) < not_after);
    }

    #[test]
    fn a_due_server_certificate_is_replaced_and_a_current_one_is_kept() -> Result<(), Error> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let resolver = ServerCertificate::new(Arc::new(Authority::generated()?), provider)?;
        let due = resolver.current.lock().map_err(|_| Error::StoredCa)?.1;
        let first = resolver.at(due - 1).ok_or(Error::StoredCa)?;
        let kept = resolver.at(due - 1).ok_or(Error::StoredCa)?;
        assert!(Arc::ptr_eq(&first, &kept), "not due yet");
        let renewed = resolver.at(due).ok_or(Error::StoredCa)?;
        assert_ne!(renewed.cert[0], first.cert[0], "a new certificate when due");
        let next_due = resolver.current.lock().map_err(|_| Error::StoredCa)?.1;
        let after = resolver.at(next_due - 1).ok_or(Error::StoredCa)?;
        assert!(
            Arc::ptr_eq(&renewed, &after),
            "the new one is kept until its own due time"
        );
        Ok(())
    }
}
