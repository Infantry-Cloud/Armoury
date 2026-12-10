//! Story 3.4 (AC 1): under `auto`, a gRPC stream that connects and then fails early is followed at
//! once by a long-poll session from a new list; a try that stored no report does not count as healthy.

use std::sync::Arc;

use agent_proto::{
    port::{REPORTS, SERVER_NAME},
    v1::{ReportRequest, report::Kind},
};
use axum::{Router, body::Bytes, extract::State, http::StatusCode, routing::post};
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
    sync::{mpsc, watch},
    time::Duration,
};
use tokio_rustls::TlsAcceptor;

use super::{
    Ended,
    renewal_tests::{Ca, TestResult},
    tests::{pod, set},
    transport::{self, Dial},
};
use crate::{
    identity::{Egress, Transport},
    watch::Relist,
};

const WITHIN: Duration = Duration::from_secs(10);

/// A port that offers `h2` and `http/1.1`: each gRPC call fails at once with `INTERNAL`, each
/// long-poll report is sent to `reports` and answered 412.
async fn failing_port(ca: &Ca) -> TestResult<(String, mpsc::UnboundedReceiver<ReportRequest>)> {
    let (key, certificate) = ca.leaf(SERVER_NAME)?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let mut config = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![CertificateDer::from(certificate)], key)?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    let (sender, reports) = mpsc::unbounded_channel();
    let routes = Router::new()
        .route(REPORTS, post(report))
        .fallback(|| async {
            let grpc = [("content-type", "application/grpc"), ("grpc-status", "13")];
            (StatusCode::OK, grpc)
        })
        .with_state(sender);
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

async fn report(
    State(reports): State<mpsc::UnboundedSender<ReportRequest>>,
    body: Bytes,
) -> StatusCode {
    match ReportRequest::decode(body) {
        Ok(request) => {
            let _ = reports.send(request);
            StatusCode::PRECONDITION_FAILED
        }
        Err(_) => StatusCode::BAD_REQUEST,
    }
}

#[tokio::test]
async fn auto_follows_an_early_grpc_failure_with_long_poll_from_a_new_list() -> TestResult {
    let ca = Ca::new()?;
    let (address, mut reports) = failing_port(&ca).await?;
    let dial = Dial {
        address,
        transport: Transport::Auto,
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
    let (ended, healthy_since) = tokio::time::timeout(WITHIN, tried).await?;
    drop(relists);

    let request = reports
        .try_recv()
        .map_err(|_| "no long-poll report after the gRPC failure")?;
    assert!(request.session.is_empty(), "a new session");
    let kind = request.report.and_then(|report| report.kind);
    assert!(matches!(kind, Some(Kind::Snapshot(_))), "{kind:?}");
    assert_eq!(
        counted.await?,
        1,
        "the long-poll session starts from a new list"
    );
    assert!(matches!(ended, Ended::Failed(_)), "{ended:?}");
    assert!(healthy_since.is_none(), "a try without a stored report");
    Ok(())
}
