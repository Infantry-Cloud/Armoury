//! The agent port: TLS ends here with `rustls`, so the control plane reads the client certificate.
//! A certificate is optional at the handshake (enrol has none); a refused cluster's connection ends.
//! One connection serves HTTP/1.1 (enrol, renew) and HTTP/2 (the gRPC report stream). Story 3.3:
//! bounded connections and streams, a first request within 30 s, and a drain at shutdown.

mod certificate;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Extension, Router,
    extract::Request,
    middleware::{self, Next},
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
    service::TowerToHyperService,
};
use rustls::{RootCertStore, ServerConfig, server::WebPkiClientVerifier};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Notify, OwnedSemaphorePermit, Semaphore, watch},
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;

use super::{
    Error, Gateway,
    authority::{self, Authority},
    enrol::{self, Peer},
    report, store,
};
use certificate::ServerCertificate;

/// A client that does not finish its handshake in this time is dropped.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// A connection needs no certificate, so one that sends no request headers in this time is dropped.
const HEADER_TIMEOUT: Duration = Duration::from_secs(30);
/// Every connection, with or without a certificate, sends its first request in this time (DW-122).
const FIRST_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// HTTP/2 pings on a report connection; a peer that answers none in the timeout is dropped.
const PING_INTERVAL: Duration = Duration::from_secs(60);
const PING_TIMEOUT: Duration = Duration::from_secs(20);
/// Ten clusters at the scale anchor need ten; the rest bounds what silent clients can hold.
const MAX_CONNECTIONS: usize = 256;
/// One report stream per agent, plus room for a renewal on the same connection.
const MAX_STREAMS: u32 = 8;
/// At shutdown, open requests get this long before the port closes (DW-118).
const DRAIN_LIMIT: Duration = Duration::from_secs(10);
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

    /// Serves until `stopping` turns true, then stops accepting, ends each report stream as
    /// `UNAVAILABLE`, lets enrol and renew requests finish, and returns within `DRAIN_LIMIT`.
    pub async fn serve(self, gateway: Gateway, mut stopping: watch::Receiver<bool>) {
        let authority = loop {
            let opened = tokio::select! {
                () = stopped(&mut stopping) => return,
                opened = gateway.authority() => opened,
            };
            match opened {
                Ok(authority) => break authority,
                Err(error) => tracing::warn!(%error, "the agent CA is not open yet; trying again"),
            }
            tokio::select! {
                () = stopped(&mut stopping) => return,
                () = tokio::time::sleep(AUTHORITY_RETRY) => {}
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
            .route_service(&reports, report::service(gateway.clone(), stopping.clone()));
        let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        let mut connections = JoinSet::new();
        let mut stop = stopping.clone();
        loop {
            tokio::select! {
                () = stopped(&mut stop) => break,
                Some(_) = connections.join_next(), if !connections.is_empty() => {}
                (slot, accepted) = accept(&self.listener, &slots) => match accepted {
                    Ok((stream, remote)) => {
                        let serving = connection(
                            acceptor.clone(),
                            stream,
                            remote,
                            gateway.clone(),
                            routes.clone(),
                            stopping.clone(),
                        );
                        connections.spawn(async move {
                            serving.await;
                            drop(slot);
                        });
                    }
                    Err(error) => {
                        tracing::warn!(%error, "accepting an agent connection failed");
                        tokio::time::sleep(ACCEPT_RETRY).await;
                    }
                },
            }
        }
        drop(self.listener);
        // A snapshot that waits for a slot ends now instead of at the drain limit.
        gateway.close_snapshot_slots();
        tracing::info!(
            connections = connections.len(),
            "the agent port stopped accepting; draining"
        );
        let drained = async { while connections.join_next().await.is_some() {} };
        if tokio::time::timeout(DRAIN_LIMIT, drained).await.is_err() {
            tracing::warn!(
                left = connections.len(),
                "agent connections still open at the drain limit are closed"
            );
        }
    }
}

/// Resolves at shutdown: when `stopping` turns true, or when its sender is gone.
pub(super) async fn stopped(stopping: &mut watch::Receiver<bool>) {
    let _ = stopping.wait_for(|stopping| *stopping).await;
}

/// The next connection, once one of the `MAX_CONNECTIONS` slots is free; the slot stays with it.
async fn accept(
    listener: &TcpListener,
    slots: &Arc<Semaphore>,
) -> (
    Option<OwnedSemaphorePermit>,
    std::io::Result<(TcpStream, SocketAddr)>,
) {
    let slot = match slots.clone().try_acquire_owned() {
        Ok(slot) => Some(slot),
        Err(_) => {
            tracing::warn!(
                limit = MAX_CONNECTIONS,
                "the agent port holds its most connections; a new one waits"
            );
            slots.clone().acquire_owned().await.ok()
        }
    };
    (slot, listener.accept().await)
}

/// One agent connection: the handshake, the revocation check, then HTTP/1.1 or HTTP/2 until it
/// closes, its certificate expires, no first request comes in time, or a drain finishes it.
async fn connection(
    acceptor: TlsAcceptor,
    stream: TcpStream,
    remote: SocketAddr,
    gateway: Gateway,
    routes: Router,
    mut stopping: watch::Receiver<bool>,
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
    let requested = Arc::new(Notify::new());
    let seen = requested.clone();
    let routes = routes.layer(Extension(peer)).layer(middleware::from_fn(
        move |request: Request, next: Next| {
            seen.notify_one();
            next.run(request)
        },
    ));
    let service = TowerToHyperService::new(routes);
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
        .max_concurrent_streams(MAX_STREAMS)
        .keep_alive_interval(PING_INTERVAL)
        .keep_alive_timeout(PING_TIMEOUT);
    let served = builder.serve_connection(TokioIo::new(tls), service);
    let mut served = std::pin::pin!(served);
    // A certificate holds its connection only until it expires; the handshake checked it once.
    let expiry = async {
        match expires.map(seconds_until) {
            Some(left) => tokio::time::sleep(left).await,
            None => std::future::pending().await,
        }
    };
    let mut expiry = std::pin::pin!(expiry);
    let first_request = std::pin::pin!(tokio::time::sleep(FIRST_REQUEST_TIMEOUT));
    let mut first_request = first_request;
    let (mut started, mut draining) = (false, false);
    let ended = loop {
        tokio::select! {
            ended = served.as_mut() => break ended,
            () = requested.notified(), if !started => started = true,
            () = first_request.as_mut(), if !started => {
                tracing::debug!(%remote, "an agent connection sent no request in time");
                return;
            }
            () = expiry.as_mut() => {
                tracing::info!(%remote, "an agent connection ended at its certificate's expiry");
                return;
            }
            () = stopped(&mut stopping), if !draining => {
                draining = true;
                served.as_mut().graceful_shutdown();
            }
        }
    };
    if let Err(error) = ended {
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
}
