//! Story 3.2 helpers: the agent's report stream, as gRPC over HTTP/2 on the agent port.
//! Story 3.3: a longer wait for a stream's end, and a control plane stopped by SIGTERM.

use std::{
    convert::Infallible,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use bytes::{BufMut, Bytes, BytesMut};
use http_body::{Body, Frame};
use hyper::{body::Incoming, client::conn::http2};
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls::pki_types::ServerName;
use serde_json::Value;
use tokio::{
    net::TcpStream,
    sync::{mpsc, oneshot},
};
use tokio_rustls::TlsConnector;

use super::{
    Server, TestResult,
    agent_identity::AgentKey,
    agent_port::{AgentPort, Trust},
    running::encode_report,
};

/// The client-streaming call `AgentReports.Report` (spec T1).
pub const REPORT: &str = "/armoury.agent.v1.AgentReports/Report";
/// How long a step of a stream, or a change of the inventory, may take.
pub const WITHIN: Duration = Duration::from_secs(30);

/// How a report stream ended.
#[derive(Debug)]
pub enum Ended {
    /// The gRPC status: 0 is OK, 3 INVALID_ARGUMENT, 4 DEADLINE_EXCEEDED, 7 PERMISSION_DENIED,
    /// 9 FAILED_PRECONDITION, 10 ABORTED, 14 UNAVAILABLE, 16 UNAUTHENTICATED.
    Status { code: u32, message: String },
    /// No gRPC status: the handshake failed, or the connection ended first.
    Closed(String),
}

impl Ended {
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Status { code: 0, .. })
    }

    /// True when the stream ended with exactly the gRPC status `code`.
    pub fn is_status(&self, code: u32) -> bool {
        matches!(self, Self::Status { code: found, .. } if *found == code)
    }

    /// True when the server refused the caller: UNAUTHENTICATED, PERMISSION_DENIED or no answer.
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::Status { code: 7 | 16, .. } | Self::Closed(_))
    }
}

/// One open report stream. Its connection runs on its own thread, so a test can block between sends.
pub struct Reports {
    frames: mpsc::Sender<Bytes>,
    ended: oneshot::Receiver<Ended>,
}

impl Reports {
    /// Sends one `Report`, given in its JSON form with the proto field names.
    pub async fn send(&self, report: &Value) -> TestResult {
        let body = encode_report(report)?;
        self.send_frame(frame(&body)).await;
        Ok(())
    }

    /// Sends bytes as they are; a closed stream drops them, so the answer tells what happened.
    pub async fn send_frame(&self, bytes: Bytes) {
        let _ = self.frames.send(bytes).await;
    }

    /// Ends the agent's side of the stream and waits for the answer.
    pub async fn finish(self) -> TestResult<Ended> {
        let Self { frames, ended } = self;
        drop(frames);
        wait(ended).await
    }

    /// Waits for the server to end the stream while the agent's side stays open.
    pub async fn ended(self) -> TestResult<Ended> {
        self.ended_within(WITHIN).await
    }

    /// As `ended`, for a server limit longer than `WITHIN`.
    pub async fn ended_within(self, limit: Duration) -> TestResult<Ended> {
        let Self { frames, ended } = self;
        let answer = wait_for(ended, limit).await;
        drop(frames);
        answer
    }
}

async fn wait(ended: oneshot::Receiver<Ended>) -> TestResult<Ended> {
    wait_for(ended, WITHIN).await
}

async fn wait_for(ended: oneshot::Receiver<Ended>, limit: Duration) -> TestResult<Ended> {
    match tokio::time::timeout(limit, ended).await {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(_)) => Err("the stream thread stopped without an answer".into()),
        Err(_) => Err(format!("the report stream did not end within {limit:?}").into()),
    }
}

impl Server {
    /// Sends SIGTERM, as Kubernetes does when it stops the Pod.
    pub fn terminate(&self) -> TestResult {
        let status = std::process::Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()?;
        if !status.success() {
            return Err(format!("kill -TERM answered {status}").into());
        }
        Ok(())
    }

    /// True when the process exits within `limit`.
    pub fn exits_within(&mut self, limit: Duration) -> TestResult<bool> {
        let started = std::time::Instant::now();
        while started.elapsed() < limit {
            if self.child.try_wait()?.is_some() {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(false)
    }
}

impl AgentPort {
    /// Opens `AgentReports.Report` with `identity` (none: no client certificate), offering only `h2`.
    pub fn open_reports(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
    ) -> TestResult<Reports> {
        let mut config = self.strict(trust, identity)?;
        config.alpn_protocols = vec![b"h2".to_vec()];
        let (frames, receiver) = mpsc::channel(16);
        let (answer, ended) = oneshot::channel();
        let (addr, server_name) = (self.addr, trust.server_name.clone());
        std::thread::spawn(move || {
            let ended = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime.block_on(drive(addr, config, server_name, receiver)),
                Err(error) => Ended::Closed(format!("no runtime: {error}")),
            };
            let _ = answer.send(ended);
        });
        Ok(Reports { frames, ended })
    }
}

impl AgentPort {
    /// One report as an HTTP/1.1 `POST` without a client certificate: the port gives such a caller
    /// no HTTP/2, so this is its only way to the report handler. The status is in the answer's headers.
    pub async fn post_report(&self, trust: &Trust, report: &Value) -> TestResult<Ended> {
        let url = format!("https://{}:{}{REPORT}", trust.server_name, self.addr.port());
        let response = self
            .connection(trust, None)?
            .post(url)
            .header("content-type", "application/grpc")
            .body(frame(&encode_report(report)?))
            .send()
            .await?;
        let status = response.status();
        Ok(grpc_status(response.headers())
            .unwrap_or_else(|| Ended::Closed(format!("HTTP {status} without a gRPC status"))))
    }
}

async fn drive(
    addr: std::net::SocketAddr,
    config: rustls::ClientConfig,
    server_name: String,
    frames: mpsc::Receiver<Bytes>,
) -> Ended {
    let closed =
        |what: &str, error: &dyn std::fmt::Display| Ended::Closed(format!("{what}: {error}"));
    let tcp = match TcpStream::connect(addr).await {
        Ok(tcp) => tcp,
        Err(error) => return closed("connect", &error),
    };
    let name = match ServerName::try_from(server_name.clone()) {
        Ok(name) => name,
        Err(error) => return closed("server name", &error),
    };
    let tls = match TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await
    {
        Ok(tls) => tls,
        Err(error) => return closed("TLS handshake", &error),
    };
    let (mut sender, connection) =
        match http2::handshake(TokioExecutor::new(), TokioIo::new(tls)).await {
            Ok(parts) => parts,
            Err(error) => return closed("HTTP/2 handshake", &error),
        };
    tokio::spawn(connection);
    let request = http::Request::post(format!("https://{server_name}{REPORT}"))
        .header("content-type", "application/grpc")
        .header("te", "trailers")
        .body(Frames(frames));
    let request = match request {
        Ok(request) => request,
        Err(error) => return closed("request", &error),
    };
    let response = match sender.send_request(request).await {
        Ok(response) => response,
        Err(error) => return closed("no answer", &error),
    };
    // A refusal before any message is a trailers-only answer: the status is in the headers.
    let (parts, mut body) = response.into_parts();
    if let Some(ended) = grpc_status(&parts.headers) {
        return ended;
    }
    loop {
        match next_frame(&mut body).await {
            Some(Ok(frame)) => {
                if let Some(ended) = frame.trailers_ref().and_then(grpc_status) {
                    return ended;
                }
            }
            Some(Err(error)) => return closed("the answer broke off", &error),
            None => {
                return Ended::Closed(format!("HTTP {} without a gRPC status", parts.status));
            }
        }
    }
}

async fn next_frame(body: &mut Incoming) -> Option<Result<Frame<Bytes>, hyper::Error>> {
    std::future::poll_fn(|context| Pin::new(&mut *body).poll_frame(context)).await
}

fn grpc_status(headers: &http::HeaderMap) -> Option<Ended> {
    let code = headers.get("grpc-status")?.to_str().ok()?.parse().ok()?;
    let message = headers
        .get("grpc-message")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    Some(Ended::Status { code, message })
}

/// The request body: each message the test sends, until the sender is dropped.
struct Frames(mpsc::Receiver<Bytes>);

impl Body for Frames {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.0
            .poll_recv(context)
            .map(|bytes| bytes.map(|bytes| Ok(Frame::data(bytes))))
    }
}

/// One gRPC message on the wire: no compression, the length, the message.
pub fn frame(message: &[u8]) -> Bytes {
    let mut bytes = BytesMut::with_capacity(message.len() + 5);
    bytes.put_u8(0);
    bytes.put_u32(u32::try_from(message.len()).unwrap_or(u32::MAX));
    bytes.put_slice(message);
    bytes.freeze()
}
