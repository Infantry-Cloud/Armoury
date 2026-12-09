//! Story 3.1 helpers: a `rustls` client of the agent port, as an agent uses it. It reads the
//! presented chain, trusts only the CA that the token names, and sends the enrol and renew calls.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};

use prost_reflect::Value;
use rustls::{
    ClientConfig, RootCertStore,
    crypto::{CryptoProvider, aws_lc_rs::default_provider},
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

use super::{
    Server, TestResult,
    agent_identity::{AgentKey, dns_names, spki_sha256},
    agent_messages::{Identity, encode, error_code, read_identity},
    closed_port,
    tls_capture::presented_chain,
};

/// `POST` with an `EnrollRequest`; the only call without a client certificate.
pub const ENROLL: &str = "/agent/v1/enroll";
/// `POST` with a `RenewRequest`, over a connection with the client certificate.
pub const RENEW: &str = "/agent/v1/renew";
pub const LISTEN_ADDR: &str = "ARMOURY_AGENT_LISTEN_ADDR";
/// Lifetime of a client certificate (`720h` by default, `1h` to `2160h`).
pub const CERTIFICATE_LIFETIME: &str = "ARMOURY_AGENT_CERTIFICATE_LIFETIME";
/// Lifetime of an enrollment token (`1h` by default, at most `24h`).
pub const TOKEN_LIFETIME: &str = "ARMOURY_AGENT_TOKEN_LIFETIME";
const PROTOBUF: &str = "application/x-protobuf";

/// What the agent port did with one call.
#[derive(Debug)]
pub enum Answer {
    /// 200 with an `IdentityResponse`.
    Issued(Identity),
    /// Another status; `code` is the name of the `IdentityError` code, empty when the body has none.
    Refused { status: u16, code: String },
    /// No HTTP answer: the handshake failed or the server closed the connection.
    Closed(String),
}

impl Answer {
    /// The identity; an error with the answer when the call gave none.
    pub fn identity(self) -> TestResult<Identity> {
        match self {
            Self::Issued(identity) => Ok(identity),
            other => Err(format!("no certificate: {other:?}").into()),
        }
    }

    /// True when the call gave no certificate because the caller is not admitted: the connection
    /// ended, or the answer is 401 or 403.
    pub fn is_refusal(&self) -> bool {
        match self {
            Self::Issued(_) => false,
            Self::Refused { status, .. } => matches!(status, 401 | 403),
            Self::Closed(_) => true,
        }
    }

    /// Asserts a 4xx answer whose error code ends with `code` (for example `TOKEN_USED`).
    pub fn assert_code(&self, code: &str, what: &str) {
        match self {
            Self::Refused { status, code: name } => {
                assert!((400..500).contains(status), "{what}: {self:?}");
                assert!(
                    name.ends_with(code),
                    "{what}: expected {code}, got {self:?}"
                );
            }
            other => panic!("{what}: expected {code}, got {other:?}"),
        }
    }
}

/// What an agent knows before it sends the token: the CA and the server name to verify.
#[derive(Clone, Debug)]
pub struct Trust {
    pub ca_der: Vec<u8>,
    pub server_name: String,
}

/// The agent listener of a served control plane.
#[derive(Clone, Copy, Debug)]
pub struct AgentPort {
    pub addr: SocketAddr,
}

impl AgentPort {
    /// A free loopback address for the agent listener.
    pub fn reserve() -> TestResult<Self> {
        Ok(Self {
            addr: SocketAddr::from((Ipv4Addr::LOCALHOST, closed_port()?)),
        })
    }

    /// The `serve_env` entry that puts the agent listener on this address.
    pub fn env(&self) -> (&'static str, Option<String>) {
        (LISTEN_ADDR, Some(self.addr.to_string()))
    }

    /// Waits until the agent listener accepts connections.
    pub fn wait(&self, server: &Server) -> TestResult {
        let started = Instant::now();
        while TcpStream::connect_timeout(&self.addr, Duration::from_secs(1)).is_err() {
            if started.elapsed() > Duration::from_secs(30) {
                return Err(format!(
                    "the agent port does not listen on {} ({LISTEN_ADDR}):\n{}",
                    self.addr,
                    server.log()
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    /// Finds the CA with the public key `ca_fingerprint` (SHA-256 of its SubjectPublicKeyInfo) in
    /// the presented chain, and the one DNS name of the server certificate.
    pub async fn trust(&self, ca_fingerprint: &[u8]) -> TestResult<Trust> {
        let chain = presented_chain(self.addr).await?;
        let mut ca_der = None;
        for certificate in &chain {
            if spki_sha256(certificate)? == ca_fingerprint {
                ca_der = Some(certificate.clone());
            }
        }
        let ca_der = ca_der.ok_or_else(|| {
            format!(
                "none of the {} presented certificates has the CA public key of the token",
                chain.len()
            )
        })?;
        let leaf = chain.first().ok_or("an empty chain")?;
        let names = dns_names(leaf)?;
        let [server_name] = names.as_slice() else {
            return Err(format!("the server certificate has not one DNS name: {names:?}").into());
        };
        Ok(Trust {
            ca_der,
            server_name: server_name.clone(),
        })
    }

    /// Enrols with `token` and `csr_der`, on a connection without a client certificate.
    pub async fn enrol(&self, trust: &Trust, token: &str, csr_der: &[u8]) -> TestResult<Answer> {
        let body = encode(
            "EnrollRequest",
            &[
                ("token", Value::String(token.to_owned())),
                ("csr_der", Value::Bytes(csr_der.to_vec().into())),
            ],
        )?;
        self.post(trust, None, ENROLL, body).await
    }

    /// Renews with `csr_der` on a connection that presents `identity`, if any.
    pub async fn renew(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
        csr_der: &[u8],
    ) -> TestResult<Answer> {
        let body = encode(
            "RenewRequest",
            &[("csr_der", Value::Bytes(csr_der.to_vec().into()))],
        )?;
        self.post(trust, identity, RENEW, body).await
    }

    /// A client that presents `identity` and keeps its connection open between calls.
    pub fn connection(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
    ) -> TestResult<reqwest::Client> {
        http(self.strict(trust, identity)?, &trust.server_name, self.addr)
    }

    /// Renews over `client`, so a connection it holds open carries the call.
    pub async fn renew_on(
        &self,
        client: &reqwest::Client,
        trust: &Trust,
        csr_der: &[u8],
    ) -> TestResult<Answer> {
        let body = encode(
            "RenewRequest",
            &[("csr_der", Value::Bytes(csr_der.to_vec().into()))],
        )?;
        self.send(client, trust, RENEW, body).await
    }

    /// The status of a `GET` on the agent port with the session cookie `cookie`.
    pub async fn get_status(&self, trust: &Trust, path: &str, cookie: &str) -> TestResult<u16> {
        let client = http(self.strict(trust, None)?, &trust.server_name, self.addr)?;
        let response = client
            .get(self.url(trust, path))
            .header("Cookie", cookie)
            .send()
            .await?;
        Ok(response.status().as_u16())
    }

    fn url(&self, trust: &Trust, path: &str) -> String {
        format!("https://{}:{}{path}", trust.server_name, self.addr.port())
    }

    /// A TLS configuration that trusts only the CA of `trust` and presents `identity`, if any.
    pub fn strict(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
    ) -> TestResult<ClientConfig> {
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(trust.ca_der.clone()))?;
        let builder = versions(Arc::new(default_provider()))?.with_root_certificates(roots);
        Ok(match identity {
            Some((certificate_der, key)) => builder.with_client_auth_cert(
                vec![CertificateDer::from(certificate_der.to_vec())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.pkcs8_der())),
            )?,
            None => builder.with_no_client_auth(),
        })
    }

    async fn post(
        &self,
        trust: &Trust,
        identity: Option<(&[u8], &AgentKey)>,
        path: &str,
        body: Vec<u8>,
    ) -> TestResult<Answer> {
        let client = self.connection(trust, identity)?;
        self.send(&client, trust, path, body).await
    }

    async fn send(
        &self,
        client: &reqwest::Client,
        trust: &Trust,
        path: &str,
        body: Vec<u8>,
    ) -> TestResult<Answer> {
        let sent = client
            .post(self.url(trust, path))
            .header("Content-Type", PROTOBUF)
            .body(body)
            .send()
            .await;
        // A hung server is a failure of the test, not a refusal.
        let response = match sent {
            Ok(response) => response,
            Err(error) if error.is_timeout() => return Err(error.into()),
            Err(error) => return Ok(Answer::Closed(format!("{error:?}"))),
        };
        let status = response.status().as_u16();
        let body = match response.bytes().await {
            Ok(body) => body,
            Err(error) if error.is_timeout() => return Err(error.into()),
            Err(error) => return Ok(Answer::Closed(format!("{error:?}"))),
        };
        if status != 200 {
            return Ok(Answer::Refused {
                status,
                code: error_code(&body).unwrap_or_default(),
            });
        }
        Ok(Answer::Issued(read_identity(&body)?))
    }
}

pub fn versions(
    provider: Arc<CryptoProvider>,
) -> TestResult<rustls::ConfigBuilder<ClientConfig, rustls::WantsVerifier>> {
    Ok(ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?)
}

/// A client with one connection: `name` resolves to `addr`, and no proxy setting applies.
pub fn http(config: ClientConfig, name: &str, addr: SocketAddr) -> TestResult<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .tls_backend_preconfigured(config)
        .resolve(name, addr)
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()?)
}
