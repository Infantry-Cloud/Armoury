//! Story 3.4 helpers: the HTTPS long-poll fallback on the agent port. Each report is one HTTP/1.1
//! `POST` of a `ReportRequest`; the messages are read from `agent.proto` at run time.

use prost::Message;
use prost_reflect::DynamicMessage;
use serde_json::{Value, json};

use super::{
    TestResult,
    agent_identity::AgentKey,
    agent_messages::descriptor,
    agent_port::{AgentPort, Trust, http},
};

/// `POST` with a `ReportRequest`, over a connection with the client certificate (spec T1).
pub const REPORTS: &str = "/agent/v1/reports";
const PROTOBUF: &str = "application/x-protobuf";

/// What the agent port did with one long-poll request.
#[derive(Debug)]
pub enum Polled {
    /// An HTTP answer. `session` is the session of a 200 `ReportResponse`, else empty.
    Answer {
        status: u16,
        session: String,
        /// True when the answer came over HTTP/1.1.
        http1: bool,
    },
    /// No HTTP answer: the handshake failed or the server closed the connection.
    Closed(String),
}

impl Polled {
    /// True when the port answered with exactly the HTTP status `expected`.
    pub fn is_status(&self, expected: u16) -> bool {
        matches!(self, Self::Answer { status, .. } if *status == expected)
    }

    /// True when the caller is not admitted: the connection ended, or the answer is 401 or 403.
    pub fn is_refusal(&self) -> bool {
        matches!(
            self,
            Self::Closed(_)
                | Self::Answer {
                    status: 401 | 403,
                    ..
                }
        )
    }

    /// The session of a 200 answer over HTTP/1.1; an error with the answer otherwise.
    pub fn session(&self) -> TestResult<String> {
        match self {
            Self::Answer {
                status: 200,
                session,
                http1: true,
            } if !session.is_empty() => Ok(session.clone()),
            other => Err(format!("the report was not stored in a session: {other:?}").into()),
        }
    }
}

/// One agent's long-poll client. It keeps its connection open between requests; the agent does so
/// for 20 s only, so each quiet heartbeat (every 30 s) arrives on a new connection.
pub struct Poller {
    client: reqwest::Client,
    url: String,
}

impl AgentPort {
    /// A long-poll client that presents `identity` (none: no client certificate) and offers only
    /// `http/1.1`, as behind a proxy that blocks HTTP/2.
    pub fn poller(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
    ) -> TestResult<Poller> {
        let mut config = self.strict(trust, identity)?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Poller {
            client: http(config, &trust.server_name, self.addr)?,
            url: format!(
                "https://{}:{}{REPORTS}",
                trust.server_name,
                self.addr.port()
            ),
        })
    }
}

impl Poller {
    /// Sends `report` (its JSON form, as `encode_report` takes it) in `session`; an empty session
    /// with a snapshot opens a new one.
    pub async fn send(&self, session: &str, report: &Value) -> TestResult<Polled> {
        self.post(report_request(session, report)?).await
    }

    /// Sends `body` as it is.
    pub async fn post(&self, body: Vec<u8>) -> TestResult<Polled> {
        let sent = self
            .client
            .post(&self.url)
            .header("Content-Type", PROTOBUF)
            .body(body)
            .send()
            .await;
        // A hung server is a failure of the test, not a refusal.
        let response = match sent {
            Ok(response) => response,
            Err(error) if error.is_timeout() => return Err(error.into()),
            Err(error) => return Ok(Polled::Closed(format!("{error:?}"))),
        };
        let status = response.status().as_u16();
        let http1 = response.version() == reqwest::Version::HTTP_11;
        let body = match response.bytes().await {
            Ok(body) => body,
            Err(error) if error.is_timeout() => return Err(error.into()),
            Err(error) => return Ok(Polled::Closed(format!("{error:?}"))),
        };
        let session = match status {
            200 => read_session(&body)?,
            _ => String::new(),
        };
        Ok(Polled::Answer {
            status,
            session,
            http1,
        })
    }
}

/// The encoded `ReportRequest` of `report` (its JSON form) in `session`.
pub fn report_request(session: &str, report: &Value) -> TestResult<Vec<u8>> {
    let request = json!({ "session": session, "report": report });
    let message = DynamicMessage::deserialize(descriptor("ReportRequest")?, &request)
        .map_err(|error| format!("ReportRequest {request}: {error}"))?;
    Ok(message.encode_to_vec())
}

/// The session of a `ReportResponse`.
fn read_session(body: &[u8]) -> TestResult<String> {
    let message = DynamicMessage::decode(descriptor("ReportResponse")?, body)?;
    let session = message
        .get_field_by_name("session")
        .and_then(|value| value.as_str().map(str::to_owned));
    session.ok_or_else(|| "ReportResponse.session is not a string".into())
}
