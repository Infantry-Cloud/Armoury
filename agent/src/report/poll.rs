//! The HTTPS long-poll fallback (Story 3.4): each report of a session goes as one HTTP/1.1 `POST` to
//! the agent port, with the same client certificate. A failed request ends the session; no resend.

use tokio::time::{Duration, Instant};

use agent_proto::{
    port::{PROTOBUF, REPORTS},
    v1::{Report, ReportRequest, ReportResponse},
};
use prost::Message;
use tokio::sync::mpsc;

use super::{Ended, channel::with_causes};
use crate::identity::{self, Egress, Identity};

/// Above the port's 90 s request deadline (a snapshot may wait for a slot there), so the agent
/// reads the port's 408 instead of its own timeout.
pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(100);
/// Below the port's 30 s header timeout, so the agent never sends on a connection the port closes.
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
/// As the gRPC channel's: an unreachable port fails the try fast, so the backoff grows.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// One long-poll client: HTTP/1.1 only, so its ClientHello offers no `h2`.
pub struct Poller {
    client: reqwest::Client,
    url: String,
}

impl Poller {
    pub fn new(
        address: &str,
        identity: &Identity,
        egress: &Egress,
    ) -> Result<Self, identity::Error> {
        let (mut config, _) = identity::mutual(identity, egress)?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        let client = identity::http_client(config, egress)?
            .http1_only()
            .pool_idle_timeout(IDLE_TIMEOUT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self {
            client,
            url: format!("https://{address}{REPORTS}"),
        })
    }

    /// Sends each report of `reports` in one session until the channel closes or a request fails;
    /// `stored` gets the time of the first stored report.
    pub async fn reports(
        self,
        mut reports: mpsc::Receiver<Report>,
        stored: &mut Option<Instant>,
    ) -> Result<(), Ended> {
        let mut session = String::new();
        while let Some(report) = reports.recv().await {
            let body = ReportRequest {
                session: session.clone(),
                report: Some(report),
            };
            let sent = (self.client.post(&self.url))
                .header("Content-Type", PROTOBUF)
                .body(body.encode_to_vec())
                .send()
                .await;
            let response = sent.map_err(|error| {
                let reason = with_causes(
                    format!("long-poll: {error}"),
                    std::error::Error::source(&error),
                );
                Ended::Failed(reason)
            })?;
            let status = response.status().as_u16();
            if status != 200 {
                return Err(refused(status));
            }
            let answer = response
                .bytes()
                .await
                .map_err(|error| Ended::Failed(format!("long-poll: {error}")))?;
            session = ReportResponse::decode(answer)
                .map_err(|error| Ended::Failed(format!("long-poll: the answer: {error}")))?
                .session;
            stored.get_or_insert_with(Instant::now);
        }
        Ok(())
    }
}

/// Why the port refused a report: 409 when a newer stream of the cluster replaced the session;
/// any other answer (412 for a lost session) ends it, and the next session starts from a new list.
pub(super) fn refused(status: u16) -> Ended {
    match status {
        409 => Ended::Replaced,
        412 => Ended::Failed("long-poll: the session is no longer live (HTTP 412)".to_owned()),
        other => Ended::Failed(format!("long-poll: the agent port answered HTTP {other}")),
    }
}
