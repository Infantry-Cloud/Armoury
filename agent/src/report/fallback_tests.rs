//! Story 3.4 (AC 1): under `auto`, long-poll follows at once a gRPC try that fails early (from a new
//! list) or cannot connect (from the same list), but not one that failed after `HEALTHY`; a try
//! counts as healthy only from a stored report.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use agent_proto::{
    port::{REPORTS, SERVER_NAME},
    v1::{ReportRequest, ReportResponse, report::Kind},
};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto,
    service::TowerToHyperService,
};
use prost::Message;
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use tokio::{
    net::TcpListener,
    sync::{Notify, mpsc, watch},
    time::{Duration, Instant},
};
use tokio_rustls::TlsAcceptor;

use super::{
    Ended, HEALTHY,
    renewal_tests::{Ca, TestResult},
    tests::{pod, set},
    transport::{self, Dial},
};
use crate::{
    identity::{Egress, Transport},
    watch::Relist,
};

const WITHIN: Duration = Duration::from_secs(10);

type Reports = mpsc::UnboundedReceiver<ReportRequest>;
/// Where the port sends each long-poll report, and how many more it answers 200.
type Answers = (mpsc::UnboundedSender<ReportRequest>, Arc<AtomicUsize>);

/// Holds each gRPC call until the test lets it fail: `arrived` tells the test, `answer` releases it.
#[derive(Clone, Default)]
struct Hold {
    arrived: Arc<Notify>,
    answer: Arc<Notify>,
}

/// A port that offers `alpn`: each gRPC call fails at once with `INTERNAL`; each long-poll report is
/// sent to the receiver, the first `stored` of them answered 200 in session `s-1`, the rest 412.
async fn port(ca: &Ca, alpn: &[&[u8]], stored: usize) -> TestResult<(String, Reports)> {
    held_port(ca, alpn, stored, None).await
}

/// As `port`, but each gRPC call fails only when `hold` releases it.
async fn held_port(
    ca: &Ca,
    alpn: &[&[u8]],
    stored: usize,
    hold: Option<Hold>,
) -> TestResult<(String, Reports)> {
    let (key, certificate) = ca.leaf(SERVER_NAME)?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let mut config = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(certificate)], key)?;
    config.alpn_protocols = alpn.iter().map(|protocol| protocol.to_vec()).collect();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    let (sender, reports) = mpsc::unbounded_channel();
    let routes = Router::new()
        .route(REPORTS, post(report))
        .fallback(move || {
            let hold = hold.clone();
            async move {
                if let Some(hold) = hold {
                    hold.arrived.notify_one();
                    hold.answer.notified().await;
                }
                let grpc = [("content-type", "application/grpc"), ("grpc-status", "13")];
                (StatusCode::OK, grpc)
            }
        })
        .with_state((sender, Arc::new(AtomicUsize::new(stored))));
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, routes) = (acceptor.clone(), routes.clone());
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let service = TowerToHyperService::new(routes);
                let _ = auto::Builder::new(TokioExecutor::new())
                    .serve_connection(TokioIo::new(tls), service)
                    .await;
            });
        }
    });
    Ok((address, reports))
}

async fn report(State((reports, stored)): State<Answers>, body: Bytes) -> Response {
    let Ok(request) = ReportRequest::decode(body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let _ = reports.send(request);
    let left = stored.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
        left.checked_sub(1)
    });
    if left.is_err() {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
    let answer = ReportResponse {
        session: "s-1".to_owned(),
    };
    answer.encode_to_vec().into_response()
}

/// One `transport::stream` to `address`: how it ended, since when it counts as healthy, and how
/// many new pod lists it asked for.
async fn stream_once(
    ca: &Ca,
    address: String,
    transport: Transport,
    within: Duration,
) -> TestResult<(Ended, Option<Instant>, usize)> {
    let dial = Dial {
        address,
        transport,
        egress: Egress::default(),
    };
    let (_identity_sender, mut identity) = watch::channel(Some(ca.identity("agent")?));
    let (_running_sender, mut running) = watch::channel(set(&[pod("a", "web:1")]));
    let (relists, mut asked) = mpsc::channel::<Relist>(4);
    let counted = tokio::spawn(async move {
        let mut count = 0;
        while let Some(answer) = asked.recv().await {
            count += 1;
            let _ = answer.send(());
        }
        count
    });
    let listed = running.borrow().clone().unwrap_or_default();
    let current = ca.identity("agent")?;
    let tried = transport::stream(
        &dial,
        &current,
        &mut identity,
        &mut running,
        &relists,
        listed,
    );
    let (ended, healthy_since) = tokio::time::timeout(within, tried).await?;
    drop(relists);
    Ok((ended, healthy_since, counted.await?))
}

fn kind(request: ReportRequest) -> Option<Kind> {
    request.report.and_then(|report| report.kind)
}

#[tokio::test]
async fn auto_follows_an_early_grpc_failure_with_long_poll_from_a_new_list() -> TestResult {
    let ca = Ca::new()?;
    let (address, mut reports) = port(&ca, &[b"h2", b"http/1.1"], 0).await?;
    let (ended, healthy_since, lists) =
        stream_once(&ca, address.clone(), Transport::Auto, WITHIN).await?;

    let request = reports
        .try_recv()
        .map_err(|_| "no long-poll report after the gRPC failure")?;
    assert!(request.session.is_empty(), "a new session");
    let kind = kind(request);
    assert!(matches!(kind, Some(Kind::Snapshot(_))), "{kind:?}");
    assert_eq!(lists, 1, "the long-poll session starts from a new list");
    assert!(matches!(ended, Ended::Failed(_)), "{ended:?}");
    assert!(healthy_since.is_none(), "a try without a stored report");

    // Forced gRPC: no long-poll try, and a stream that connected counts from its start.
    let (ended, healthy_since, lists) = stream_once(&ca, address, Transport::Grpc, WITHIN).await?;
    assert!(matches!(ended, Ended::Failed(_)), "{ended:?}");
    assert!(healthy_since.is_some(), "the gRPC stream connected");
    assert_eq!(lists, 0);
    assert!(reports.try_recv().is_err(), "no long-poll report");
    Ok(())
}

#[tokio::test]
async fn auto_follows_a_failed_grpc_connect_with_long_poll_from_the_same_list() -> TestResult {
    let ca = Ca::new()?;
    // No `h2`, as behind a proxy that blocks HTTP/2: the gRPC handshake fails before any report.
    let (address, mut reports) = port(&ca, &[b"http/1.1"], 1).await?;
    let (ended, healthy_since, lists) = stream_once(&ca, address, Transport::Auto, WITHIN).await?;

    let first = reports.try_recv().map_err(|_| "no long-poll snapshot")?;
    assert!(first.session.is_empty(), "a new session");
    let first = kind(first);
    assert!(matches!(first, Some(Kind::Snapshot(_))), "{first:?}");
    // The heartbeat goes in the session of the answer; its 412 ends the stream.
    let next = reports.try_recv().map_err(|_| "no report in the session")?;
    assert_eq!(next.session, "s-1");
    assert_eq!(lists, 0, "the list that gRPC did not send");
    assert!(matches!(ended, Ended::Failed(_)), "{ended:?}");
    assert!(healthy_since.is_some(), "healthy from the stored snapshot");
    Ok(())
}

#[tokio::test]
async fn auto_keeps_to_grpc_after_a_stream_that_failed_once_healthy() -> TestResult {
    let ca = Ca::new()?;
    let hold = Hold::default();
    let (address, mut reports) =
        held_port(&ca, &[b"h2", b"http/1.1"], 0, Some(hold.clone())).await?;
    // The test's own deadline runs on the clock that the stream ages by.
    let tried = stream_once(&ca, address, Transport::Auto, HEALTHY + WITHIN);
    let aged = async {
        // A gRPC call that never arrives fails the test instead of hanging it.
        tokio::time::timeout(WITHIN, hold.arrived.notified()).await?;
        tokio::time::pause();
        tokio::time::advance(HEALTHY).await;
        tokio::time::resume();
        hold.answer.notify_one();
        Ok(())
    };
    let ((ended, healthy_since, lists), ()) = tokio::try_join!(tried, aged)?;

    assert!(matches!(ended, Ended::Failed(_)), "{ended:?}");
    let since = healthy_since.ok_or("the gRPC stream connected")?;
    assert!(since.elapsed() >= HEALTHY);
    assert_eq!(lists, 0, "no new list for a long-poll try");
    assert!(reports.try_recv().is_err(), "no long-poll report");
    Ok(())
}
