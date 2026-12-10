//! The HTTPS long-poll fallback (Story 3.4): `POST /agent/v1/reports` carries one report of a session
//! and stores it as the gRPC stream does. The cluster comes from the client certificate only.

use std::time::Duration;

use agent_proto::{
    port::{PROTOBUF, REPORT_LIMIT, REPORTS},
    v1::{ReportRequest, ReportResponse, report::Kind},
};
use axum::{
    Extension, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use http::{HeaderValue, StatusCode, header::CONTENT_TYPE};
use prost::Message;
use tokio::{sync::watch, time::Instant};
use tonic::Code;
use uuid::Uuid;

use super::{
    Gateway,
    enrol::Peer,
    report::{self, Caller, Lost},
    running::Transport,
    store,
};

/// A request ends by this deadline, so a client that trickles its body holds no task for ever.
const REQUEST_DEADLINE: Duration = Duration::from_secs(90);
/// The largest report and its session ID.
const BODY_LIMIT: usize = REPORT_LIMIT + 1024;

#[derive(Clone, Debug)]
struct Polling {
    gateway: Gateway,
    stopping: watch::Receiver<bool>,
}

/// The route of each connection; `Peer` comes from its TLS handshake, `stopping` turns true at shutdown.
pub fn routes(gateway: Gateway, stopping: watch::Receiver<bool>) -> Router {
    let polling = Polling { gateway, stopping };
    Router::new()
        .route(REPORTS, post(reports))
        .route_layer(middleware::from_fn_with_state(polling.clone(), gate))
        .route_layer(middleware::from_fn(deadline))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(polling)
}

/// Refuses a caller without an admitted certificate, and every caller at shutdown, before its body
/// is read: only an admitted agent may make the port buffer a report (as `enrol::admit` does).
async fn gate(
    State(polling): State<Polling>,
    Extension(peer): Extension<Peer>,
    request: Request,
    next: Next,
) -> Response {
    let Some((cluster, generation)) = peer.0 else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    // A dropped sender also means shutdown, as for the gRPC stream (`listener::stopped`).
    if *polling.stopping.borrow() || polling.stopping.has_changed().is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    // Each request: a certificate refused on an open connection gets 403, also after its session ended.
    match polling.gateway.admitted(cluster, generation).await {
        Ok(()) => next.run(request).await,
        Err(status) => status.into_response(),
    }
}

/// A late request stores nothing more: its transaction rolls back, and the agent starts a new session.
async fn deadline(request: Request, next: Next) -> Response {
    tokio::time::timeout(REQUEST_DEADLINE, next.run(request))
        .await
        .unwrap_or_else(|_| StatusCode::REQUEST_TIMEOUT.into_response())
}

async fn reports(
    State(polling): State<Polling>,
    Extension(peer): Extension<Peer>,
    body: Bytes,
) -> Response {
    let Some((cluster, generation)) = peer.0 else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let caller = Caller {
        cluster,
        generation,
        transport: Transport::LongPoll,
    };
    match polling.gateway.poll(caller, &body).await {
        Ok(session) => {
            let answer = ReportResponse {
                session: session.to_string(),
                ..Default::default()
            };
            let mut response = (StatusCode::OK, answer.encode_to_vec()).into_response();
            let protobuf = HeaderValue::from_static(PROTOBUF);
            response.headers_mut().insert(CONTENT_TYPE, protobuf);
            response
        }
        Err(status) => status.into_response(),
    }
}

/// The HTTP answer to a refusal of `Gateway::store`.
fn http_status(status: &tonic::Status) -> StatusCode {
    match status.code() {
        Code::InvalidArgument => StatusCode::BAD_REQUEST,
        Code::PermissionDenied => StatusCode::FORBIDDEN,
        Code::Aborted => StatusCode::CONFLICT,
        Code::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// A new session ID: random, so no agent can guess another's.
fn session_id() -> Option<Uuid> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).ok()?;
    Some(uuid::Builder::from_random_bytes(random).into_uuid())
}

impl Gateway {
    /// 403 for a certificate that is revoked or of an earlier generation.
    async fn admitted(&self, cluster: Uuid, generation: i64) -> Result<(), StatusCode> {
        let admitted = async {
            let mut sql = self.pool.acquire().await?;
            store::admitted(&mut sql, cluster, generation).await
        };
        match admitted.await {
            Ok(true) => Ok(()),
            Ok(false) => Err(StatusCode::FORBIDDEN),
            Err(error) => Err(http_status(&report::internal(cluster, &error))),
        }
    }

    /// Stores the report of `body` in its session, or in a new one for a snapshot without a session.
    async fn poll(&self, caller: Caller, body: &[u8]) -> Result<Uuid, StatusCode> {
        let request = ReportRequest::decode(body).map_err(|_| StatusCode::BAD_REQUEST)?;
        let kind =
            (request.report.and_then(|report| report.kind)).ok_or(StatusCode::BAD_REQUEST)?;
        let opens = request.session.is_empty() && matches!(kind, Kind::Snapshot(_));
        let write = report::validated(kind).map_err(|invalid| {
            // The gRPC status carries this reason to the agent; a 400 has no body, so it is logged here.
            tracing::info!(cluster_id = %caller.cluster, reason = invalid.0, "a long-poll report is not valid");
            StatusCode::BAD_REQUEST
        })?;
        let now = Instant::now();
        let (session, place) = if opens {
            // Again after the body arrived: a certificate refused since `gate` must not end the
            // newest stream of its cluster.
            self.admitted(caller.cluster, caller.generation).await?;
            let session = session_id().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
            (
                session,
                self.streams.open_session(session, caller.cluster, now),
            )
        } else {
            // A delta or heartbeat without a live session: the agent relists and opens a new one.
            let gone = StatusCode::PRECONDITION_FAILED;
            let session = Uuid::parse_str(&request.session).map_err(|_| gone)?;
            let place =
                (self.streams.resume(session, caller.cluster, now)).map_err(|lost| match lost {
                    Lost::Gone => gone,
                    Lost::Replaced => http_status(&report::replaced(caller.cluster)),
                })?;
            (session, place)
        };
        if let Err(status) = self.store(caller, place, write).await {
            // No resend: the agent starts a new session from a new list.
            self.streams.end_session(session);
            return Err(http_status(&status));
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use agent_proto::v1::{Heartbeat, Report};
    use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

    use super::*;
    use crate::{agentgw::Config, keyring::MasterKeys};

    /// A gateway whose database no request reaches: each store fails fast.
    fn unreachable() -> Gateway {
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(200))
            .connect_lazy_with(PgConnectOptions::new().host("127.0.0.1").port(9));
        let keys = MasterKeys::new(&"k".repeat(64), None).unwrap();
        let config = Config {
            listen: ([127, 0, 0, 1], 0).into(),
            certificate_lifetime: Duration::from_secs(3600),
            token_lifetime: Duration::from_secs(3600),
            stale_after: Duration::from_secs(300),
            disconnected_after: Duration::from_secs(3600),
            operator: None,
        };
        Gateway::new(pool, keys, config)
    }

    #[tokio::test]
    async fn a_failed_store_answers_500_and_ends_the_session() {
        let gateway = unreachable();
        let (cluster, session) = (Uuid::from_u128(7), Uuid::from_u128(8));
        gateway
            .streams
            .open_session(session, cluster, Instant::now());
        let heartbeat = ReportRequest {
            session: session.to_string(),
            report: Some(Report {
                kind: Some(Kind::Heartbeat(Heartbeat::default())),
                ..Default::default()
            }),
        };
        let caller = Caller {
            cluster,
            generation: 1,
            transport: Transport::LongPoll,
        };
        let answer = gateway.poll(caller, &heartbeat.encode_to_vec()).await;
        assert_eq!(answer, Err(StatusCode::INTERNAL_SERVER_ERROR));
        // No resend: the agent's next request in this session is refused, so it relists.
        let resumed = gateway.streams.resume(session, cluster, Instant::now());
        assert_eq!(resumed, Err(Lost::Gone));
    }

    #[test]
    fn each_refusal_of_a_store_has_its_http_status() {
        let status = |code| http_status(&tonic::Status::new(code, ""));
        assert_eq!(status(Code::InvalidArgument), StatusCode::BAD_REQUEST);
        assert_eq!(status(Code::PermissionDenied), StatusCode::FORBIDDEN);
        assert_eq!(status(Code::Aborted), StatusCode::CONFLICT);
        assert_eq!(status(Code::Unavailable), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(status(Code::Internal), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
