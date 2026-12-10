//! A fake agent port. It reads each ClientHello before it answers (and can drop one that offers
//! `h2`, as a proxy that blocks HTTP/2 does), speaks HTTP/1.1 only, enrols with a test CA and
//! answers the long-poll reports. Each step is an event that the tests read in order.

mod calls;

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU16, AtomicU64, Ordering},
    },
    time::Instant,
};

use agent_proto::{
    port::{ENROLL, SERVER_NAME},
    v1::report::Kind,
};
use axum::{Extension, Router, routing::post};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto,
    service::TowerToHyperService,
};
use prost_reflect::DescriptorPool;
use rustls::{
    RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    server::{Acceptor, WebPkiClientVerifier},
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::mpsc,
};
use tokio_rustls::LazyConfigAcceptor;

use crate::{
    TestResult, WITHIN,
    pki::{Ca, Pair},
};

/// `POST` with a `ReportRequest`, over a connection with the client certificate (spec T1).
pub const REPORTS: &str = "/agent/v1/reports";

/// One long-poll request as the port received it.
#[derive(Clone)]
pub struct Reported {
    /// Empty when the request asks for a new session.
    pub session: String,
    pub kind: Kind,
    /// The client certificate of the connection.
    pub certificate_der: Vec<u8>,
}

impl std::fmt::Debug for Reported {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match &self.kind {
            Kind::Snapshot(snapshot) => format!("snapshot {:?}", pod_names(&snapshot.pods)),
            Kind::Delta(delta) => format!("delta {:?}", pod_names(&delta.upserted)),
            Kind::Heartbeat(_) => "heartbeat".to_owned(),
        };
        write!(formatter, "Reported({kind} in session {:?})", self.session)
    }
}

/// The names of `pods`, in the order of the message.
pub fn pod_names(pods: &[agent_proto::v1::PodContainers]) -> Vec<&str> {
    pods.iter().map(|pod| pod.pod.as_str()).collect()
}

/// What the agent did at the port, in order.
#[derive(Clone, Debug)]
pub enum Event {
    /// A TLS ClientHello with these ALPN protocols; `dropped` when the port ended it for `h2`.
    Hello {
        alpn: Vec<String>,
        dropped: bool,
    },
    /// An enrolment with this token.
    Enrolled {
        token: String,
    },
    Report(Reported),
}

impl Event {
    /// True for a ClientHello that offers `h2`: the gRPC report stream.
    pub fn offers_h2(&self) -> bool {
        matches!(self, Self::Hello { alpn, .. } if alpn.iter().any(|protocol| protocol == "h2"))
    }
}

/// What the port presents and how it treats the agent.
pub struct Options {
    /// The built-in agent CA: it signs client certificates and enrolment returns it.
    pub agents: Arc<Ca>,
    /// The server certificate and key, and the rest of the presented chain.
    pub server: Pair,
    pub intermediates: Vec<Vec<u8>>,
    /// True for a network that drops each connection whose ClientHello offers `h2`.
    pub drop_h2: bool,
    /// The CA that enrolment returns instead of `agents`, for a server that lies.
    pub returned_ca: Option<Vec<u8>>,
}

impl Options {
    /// The built-in presentation: a certificate for the port's fixed name, and the agents CA.
    pub fn built_in(agents: &Arc<Ca>) -> TestResult<Self> {
        Ok(Self {
            agents: agents.clone(),
            server: agents.leaf(SERVER_NAME)?,
            // The real port presents its CA too: an enrolling agent finds it by the token's fingerprint.
            intermediates: vec![agents.der.clone()],
            drop_h2: false,
            returned_ca: None,
        })
    }
}

struct Shared {
    agents: Arc<Ca>,
    returned_ca: Vec<u8>,
    drop_h2: bool,
    tls: Arc<ServerConfig>,
    /// The messages of the fallback, read from `agent.proto` when the port starts.
    messages: Option<DescriptorPool>,
    events: mpsc::UnboundedSender<Event>,
    /// The HTTP status of the next report answer when not zero.
    fail_next: AtomicU16,
    sessions: AtomicU64,
}

/// The client certificate of one connection.
#[derive(Clone)]
struct Peer(Option<Vec<u8>>);

pub struct Port {
    pub addr: SocketAddr,
    events: mpsc::UnboundedReceiver<Event>,
    /// Every event read so far, oldest first.
    pub history: Vec<Event>,
    shared: Arc<Shared>,
}

impl Port {
    /// Serves on a free loopback port.
    pub async fn start(options: Options) -> TestResult<Self> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(options.agents.der.clone()))?;
        let clients =
            WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                .allow_unauthenticated()
                .build()?;
        let mut chain = vec![CertificateDer::from(options.server.certificate_der)];
        chain.extend(options.intermediates.into_iter().map(CertificateDer::from));
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(options.server.key_der));
        let mut tls = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_client_cert_verifier(clients)
            .with_single_cert(chain, key)?;
        // No `h2`: a gRPC client cannot connect, so `auto` reaches its fallback.
        tls.alpn_protocols = vec![b"http/1.1".to_vec()];

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let (sender, events) = mpsc::unbounded_channel();
        let returned_ca = options.returned_ca;
        let shared = Arc::new(Shared {
            returned_ca: returned_ca.unwrap_or_else(|| options.agents.der.clone()),
            agents: options.agents,
            drop_h2: options.drop_h2,
            tls: Arc::new(tls),
            messages: calls::messages(),
            events: sender,
            fail_next: AtomicU16::new(0),
            sessions: AtomicU64::new(0),
        });
        let serving = shared.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(connection(tcp, serving.clone()));
            }
        });
        Ok(Self {
            addr,
            events,
            history: Vec::new(),
            shared,
        })
    }

    /// Answers the next report with the HTTP status `status` and stores nothing for it.
    pub fn fail_next_report(&self, status: u16) {
        self.shared.fail_next.store(status, Ordering::SeqCst);
    }

    /// The next event that `pick` takes, within `WITHIN`; every event read goes to `history`.
    pub async fn next<T>(
        &mut self,
        what: &str,
        mut pick: impl FnMut(&Event) -> Option<T>,
    ) -> TestResult<T> {
        let started = Instant::now();
        loop {
            let left = WITHIN.saturating_sub(started.elapsed());
            let event = match tokio::time::timeout(left, self.events.recv()).await {
                Ok(Some(event)) => event,
                Ok(None) => return Err("the fake agent port stopped".into()),
                Err(_) => {
                    let seen = &self.history;
                    return Err(
                        format!("{what}: not within {WITHIN:?}; the port saw {seen:?}").into(),
                    );
                }
            };
            let picked = pick(&event);
            self.history.push(event);
            if let Some(picked) = picked {
                return Ok(picked);
            }
        }
    }

    /// Reads every event that has arrived into `history`, without a wait.
    pub fn drain(&mut self) -> &[Event] {
        while let Ok(event) = self.events.try_recv() {
            self.history.push(event);
        }
        &self.history
    }

    /// The next long-poll report.
    pub async fn report(&mut self, what: &str) -> TestResult<Reported> {
        self.next(what, |event| match event {
            Event::Report(reported) => Some(reported.clone()),
            _ => None,
        })
        .await
    }
}

async fn connection(tcp: TcpStream, shared: Arc<Shared>) {
    let Ok(start) = LazyConfigAcceptor::new(Acceptor::default(), tcp).await else {
        return;
    };
    let alpn: Vec<String> = start
        .client_hello()
        .alpn()
        .into_iter()
        .flatten()
        .map(|protocol| String::from_utf8_lossy(protocol).into_owned())
        .collect();
    let dropped = shared.drop_h2 && alpn.iter().any(|protocol| protocol == "h2");
    let _ = shared.events.send(Event::Hello { alpn, dropped });
    if dropped {
        return;
    }
    let Ok(tls) = start.into_stream(shared.tls.clone()).await else {
        return;
    };
    let presented = tls.get_ref().1.peer_certificates().and_then(<[_]>::first);
    let peer = Peer(presented.map(|certificate| certificate.to_vec()));
    let routes = Router::new()
        .route(ENROLL, post(calls::enrol))
        .route(REPORTS, post(calls::reports))
        .with_state(shared)
        .layer(Extension(peer));
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder = builder.http1_only();
    let _ = builder
        .serve_connection(TokioIo::new(tls), TowerToHyperService::new(routes))
        .await;
}
