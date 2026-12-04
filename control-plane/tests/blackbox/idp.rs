//! A fake OpenID Connect provider on a loopback port for the Story 1.4 OIDC tests.
//!
//! It serves discovery, JWKS and the token endpoint, and signs RS256 ID tokens with a key made at
//! run time, so no private key is committed. The browser step is skipped: a test reads the
//! authorize redirect of the control plane, then grants a code for an ID token that it builds.
//! It is a test double, not an oracle: the assertions stay in the test files.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use aws_lc_rs::{
    rand::SystemRandom,
    rsa::{KeyPair, KeySize},
    signature::{KeyPair as _, RSA_PKCS1_SHA256},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    Response, Server, TestResult,
    auth::{SetCookie, parse_set_cookie},
};

pub const AUTHORIZE: &str = "/api/v1/auth/oidc/authorize";
pub const CALLBACK: &str = "/api/v1/auth/oidc/callback";
pub const AUTH_CONFIG: &str = "/api/v1/auth/config";
/// The cookie that holds `state`, `nonce` and the PKCE verifier during one sign-in.
pub const FLOW_COOKIE: &str = "__Host-armoury-oidc";
pub const CLIENT_ID: &str = "armoury";
pub const REDIRECT_URL: &str = "https://armoury.test/api/v1/auth/oidc/callback";
/// The IdP groups that `ARMOURY_OIDC_ROLES` maps in these tests.
pub const ADMINS: &str = "armoury-admins";
pub const ANALYSTS: &str = "armoury-analysts";
pub const AUDITORS: &str = "armoury-auditors";
const KEY_ID: &str = "test-key";

/// `ARMOURY_OIDC_*` for `issuer`; scopes and claim names take the binary defaults (the Helm defaults).
pub fn oidc_env(issuer: &str, client_secret: Option<&str>) -> Vec<(&'static str, Option<String>)> {
    let roles = json!({ "admin": [ADMINS], "analyst": [ANALYSTS], "auditor": [AUDITORS] });
    vec![
        ("ARMOURY_OIDC_ISSUER", Some(issuer.to_owned())),
        ("ARMOURY_OIDC_CLIENT_ID", Some(CLIENT_ID.to_owned())),
        (
            "ARMOURY_OIDC_CLIENT_SECRET",
            client_secret.map(str::to_owned),
        ),
        ("ARMOURY_OIDC_REDIRECT_URL", Some(REDIRECT_URL.to_owned())),
        ("ARMOURY_OIDC_ROLES", Some(roles.to_string())),
    ]
}

/// How the IdP answers discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Discovery {
    Serve,
    /// A 302 to another URL: a client that follows redirects would fetch it.
    RedirectTo(String),
}

/// One code exchange at the token endpoint.
#[derive(Clone, Debug)]
pub struct TokenRequest {
    pub form: HashMap<String, String>,
    /// The client secret from `Authorization: Basic` or the form, if any.
    pub client_secret: Option<String>,
    /// True when the code was known and `S256(code_verifier)` matched its challenge.
    pub granted: bool,
}

struct Grant {
    id_token: String,
    code_challenge: String,
}

struct State {
    discovery: Discovery,
    requests: Vec<String>,
    grants: HashMap<String, Grant>,
    token_requests: Vec<TokenRequest>,
    next_code: u64,
}

/// The fake provider; the issuer is `http://127.0.0.1:<port>` (an `http` issuer only on loopback).
pub struct Idp {
    addr: SocketAddr,
    key: Arc<KeyPair>,
    state: Arc<Mutex<State>>,
}

impl Idp {
    pub fn start() -> TestResult<Self> {
        Self::start_with(Discovery::Serve)
    }

    pub fn start_with(discovery: Discovery) -> TestResult<Self> {
        let key =
            Arc::new(KeyPair::generate(KeySize::Rsa2048).map_err(|_| "RSA key generation failed")?);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(State {
            discovery,
            requests: Vec::new(),
            grants: HashMap::new(),
            token_requests: Vec::new(),
            next_code: 0,
        }));
        let (shared, public) = (Arc::clone(&state), Arc::clone(&key));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (state, key) = (Arc::clone(&shared), Arc::clone(&public));
                std::thread::spawn(move || {
                    // A broken request must not stop the IdP; the test sees the missing answer.
                    let _ = answer(stream, addr, &key, &state);
                });
            }
        });
        Ok(Self { addr, key, state })
    }

    pub fn issuer(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Every request line so far.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    pub fn token_requests(&self) -> Vec<TokenRequest> {
        lock(&self.state).token_requests.clone()
    }

    /// Valid claims for `sub` and the `nonce` of the authorize request, before the test adds more.
    pub fn claims(&self, sub: &str, nonce: &str) -> Value {
        let now = now();
        json!({
            "iss": self.issuer(),
            "aud": CLIENT_ID,
            "sub": sub,
            "iat": now,
            "exp": now + 300,
            "nonce": nonce,
        })
    }

    /// An RS256 JWT over `claims`, signed with the key in the JWKS.
    pub fn sign(&self, claims: &Value) -> TestResult<String> {
        let header = json!({ "alg": "RS256", "typ": "JWT", "kid": KEY_ID });
        let input = format!("{}.{}", encode_json(&header), encode_json(claims));
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                input.as_bytes(),
                &mut signature,
            )
            .map_err(|_| "RS256 signing failed")?;
        Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }

    /// Stores `id_token` for a new code; the token endpoint gives it only to the PKCE verifier
    /// of `code_challenge`, one time.
    pub fn grant(&self, id_token: String, code_challenge: &str) -> String {
        let mut state = lock(&self.state);
        state.next_code += 1;
        let code = format!("code-{}-{}", state.next_code, super::secret());
        state.grants.insert(
            code.clone(),
            Grant {
                id_token,
                code_challenge: code_challenge.to_owned(),
            },
        );
        code
    }
}

/// Base64url JSON, the encoding of a JWT part.
pub fn encode_json(value: &Value) -> String {
    URL_SAFE_NO_PAD.encode(value.to_string())
}

/// The PKCE S256 challenge of a verifier.
pub fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The answer to `GET /api/v1/auth/oidc/authorize`: the redirect to the IdP and the flow cookie.
#[derive(Debug)]
pub struct Started {
    /// The `Location` header.
    pub location: String,
    /// The decoded query of `location`.
    pub params: HashMap<String, String>,
    pub flow_cookie: SetCookie,
}

impl Started {
    pub fn param(&self, name: &str) -> TestResult<&str> {
        self.params.get(name).map(String::as_str).ok_or_else(|| {
            format!("the authorize redirect has no {name}: {}", self.location).into()
        })
    }
}

impl Server {
    /// Starts an OIDC sign-in; an error unless the answer is a 303 with the flow cookie.
    pub fn start_oidc(&self) -> TestResult<Started> {
        let response = self.get(AUTHORIZE)?;
        let location = response.location()?;
        if response.status != 303 {
            return Err(format!(
                "authorize answered {}: {location} {}",
                response.status, response.body
            )
            .into());
        }
        let query = location.split_once('?').map_or("", |(_, query)| query);
        Ok(Started {
            params: decode_form(query).into_iter().collect(),
            flow_cookie: response.cookie(FLOW_COOKIE)?,
            location,
        })
    }

    /// `GET /api/v1/auth/oidc/callback?<query>`, with the flow cookie `flow` if given.
    pub fn callback(&self, query: &str, flow: Option<&str>) -> TestResult<Response> {
        let path = format!("{CALLBACK}?{query}");
        match flow {
            Some(value) => {
                let cookie = format!("{FLOW_COOKIE}={value}");
                self.send("GET", &path, &[("Cookie", &cookie)], "")
            }
            None => self.get(&path),
        }
    }
}

impl Response {
    /// The one `Location` header.
    pub fn location(&self) -> TestResult<String> {
        match self.header_values("location").as_slice() {
            [location] => Ok((*location).to_owned()),
            other => Err(format!(
                "expected one Location header, got {other:?} (status {}: {})",
                self.status, self.body
            )
            .into()),
        }
    }

    /// Every `Set-Cookie` header of the cookie `name`.
    pub fn cookies_named(&self, name: &str) -> Vec<SetCookie> {
        self.header_values("set-cookie")
            .into_iter()
            .map(parse_set_cookie)
            .filter(|cookie| cookie.name == name)
            .collect()
    }

    /// Asserts the redirect of a failed OIDC sign-in: `Location`, no session and a cleared flow cookie.
    pub fn assert_oidc_refused(&self, error: &str, what: &str) -> TestResult {
        assert_eq!(self.status, 303, "{what}: {}", self.body);
        assert_eq!(
            self.location()?,
            format!("/sign-in?error={error}"),
            "{what}"
        );
        assert!(
            self.cookies_named(super::auth::COOKIE).is_empty(),
            "{what}: no session cookie"
        );
        let flow = self.cookie(FLOW_COOKIE)?;
        assert!(
            flow.value.is_empty() && flow.has("max-age=0"),
            "{what}: the flow cookie is cleared: {flow:?}"
        );
        Ok(())
    }
}

/// `application/x-www-form-urlencoded` pairs, also a URL query.
pub fn decode_form(text: &str) -> Vec<(String, String)> {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(name), percent_decode(value))
        })
        .collect()
}

/// Encodes a query value: everything except unreserved characters.
pub fn encode_query_value(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let hex = |byte: u8| (byte as char).to_digit(16);
                match (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                    (Some(high), Some(low)) => {
                        out.push((high * 16 + low) as u8);
                        index += 2;
                    }
                    _ => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn answer(
    stream: TcpStream,
    addr: SocketAddr,
    key: &KeyPair,
    state: &Mutex<State>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut stream = stream;

    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    lock(state).requests.push(format!("{method} {target}"));

    let issuer = format!("http://{addr}");
    let path = target.split('?').next().unwrap_or_default();
    let (status, extra, body) = match (method.as_str(), path) {
        ("GET", "/.well-known/openid-configuration") => match lock(state).discovery.clone() {
            Discovery::Serve => (200, String::new(), discovery(&issuer).to_string()),
            Discovery::RedirectTo(url) => (302, format!("Location: {url}\r\n"), String::new()),
        },
        ("GET", "/jwks") => (200, String::new(), jwks(key).to_string()),
        ("POST", "/token") => {
            let form: HashMap<String, String> = decode_form(&String::from_utf8_lossy(&body))
                .into_iter()
                .collect();
            token(state, form, headers.get("authorization"))
        }
        _ => (
            404,
            String::new(),
            json!({ "error": "not_found" }).to_string(),
        ),
    };
    let reason = match status {
        200 => "OK",
        302 => "Found",
        400 => "Bad Request",
        _ => "Not Found",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

fn discovery(issuer: &str) -> Value {
    json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "jwks_uri": format!("{issuer}/jwks"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
        "scopes_supported": ["openid", "profile", "email"],
    })
}

fn jwks(key: &KeyPair) -> Value {
    let public = key.public_key();
    json!({ "keys": [{
        "kty": "RSA",
        "use": "sig",
        "alg": "RS256",
        "kid": KEY_ID,
        "n": URL_SAFE_NO_PAD.encode(public.modulus().big_endian_without_leading_zero()),
        "e": URL_SAFE_NO_PAD.encode(public.exponent().big_endian_without_leading_zero()),
    }]})
}

/// The code exchange: one use per code, and only with the verifier of its challenge.
fn token(
    state: &Mutex<State>,
    form: HashMap<String, String>,
    authorization: Option<&String>,
) -> (u16, String, String) {
    let basic_secret = authorization
        .and_then(|value| value.strip_prefix("Basic "))
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .and_then(|decoded| String::from_utf8(decoded).ok())
        .and_then(|pair| {
            pair.split_once(':')
                .map(|(_, secret)| percent_decode(secret))
        });
    let client_secret = basic_secret.or_else(|| form.get("client_secret").cloned());

    let mut state = lock(state);
    let grant = form
        .get("code")
        .and_then(|code| state.grants.remove(code))
        .filter(|grant| {
            form.get("grant_type").map(String::as_str) == Some("authorization_code")
                && form.get("redirect_uri").map(String::as_str) == Some(REDIRECT_URL)
                && form
                    .get("code_verifier")
                    .is_some_and(|verifier| s256(verifier) == grant.code_challenge)
        });
    state.token_requests.push(TokenRequest {
        form,
        client_secret,
        granted: grant.is_some(),
    });
    match grant {
        Some(grant) => (
            200,
            String::new(),
            json!({
                "access_token": format!("access-{}", super::secret()),
                "token_type": "Bearer",
                "expires_in": 300,
                "id_token": grant.id_token,
            })
            .to_string(),
        ),
        None => (
            400,
            String::new(),
            json!({ "error": "invalid_grant" }).to_string(),
        ),
    }
}
