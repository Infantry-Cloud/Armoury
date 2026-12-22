//! A Grype DB listing stub (Story 4.1, served with `feed_stub::serve`): `latest.json` and its
//! archives, with a switchable version, tampered bytes, an outage and a request log. Each archive
//! holds the `grype db status` JSON of its DB, which the fake Grype prints after `db import`.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

use super::{TestResult, feed_archives::sha256_hex, feed_stub::serve};

/// The listing path, as the Grype DB service serves it.
const LISTING: &str = "/databases/v6/latest.json";

/// The listed DB: its archive file name and bytes, schema version and build time.
struct Listed {
    name: String,
    bytes: Vec<u8>,
    schema: String,
    built: String,
}

#[derive(Default)]
struct Listing {
    /// None answers 404.
    listed: Option<Listed>,
    /// Every published archive by file name, so an old one is still served.
    archives: Vec<(String, Vec<u8>)>,
    /// The archive is served one byte longer than its listed checksum says.
    tampered: bool,
    /// The listing answers 503.
    failing: bool,
    /// The path of each request, in order.
    requests: Vec<String>,
}

type Shared = Arc<Mutex<Listing>>;

pub struct GrypeListing {
    addr: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Listing>) -> MutexGuard<'_, Listing> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The archive file name of a version, like the service's `vulnerability-db_<schema>_<built>_<n>.tar.zst`.
fn file_name(schema: &str, built: &str) -> String {
    format!("vulnerability-db_{schema}_{built}_1796451624.tar.zst")
}

impl GrypeListing {
    pub fn start() -> TestResult<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state: Shared = Arc::default();
        let router = Router::new()
            .fallback(answer)
            .with_state(Arc::clone(&state));
        serve(listener, router)?;
        Ok(Self { addr, state })
    }

    pub fn url(&self) -> String {
        format!("http://{}{LISTING}", self.addr)
    }

    /// The archive URL of a published version, as the control plane records it.
    pub fn archive_url(&self, schema: &str, built: &str) -> String {
        format!(
            "http://{}/databases/v6/{}",
            self.addr,
            file_name(schema, built)
        )
    }

    /// Lists the DB `<schema>_<built>`; gives its checksum.
    pub fn publish(&self, schema: &str, built: &str) -> String {
        let status = json!({ "schemaVersion": schema, "from": "manual import", "built": built,
            "path": "vulnerability.db", "valid": true });
        self.publish_archive(schema, built, status.to_string().into_bytes())
    }

    /// Lists the DB `<schema>_<built>` with the archive `bytes` (a real one for the real Grype); gives
    /// its checksum.
    pub fn publish_archive(&self, schema: &str, built: &str, bytes: Vec<u8>) -> String {
        let checksum = format!("sha256:{}", sha256_hex(&bytes));
        let name = file_name(schema, built);
        let mut listing = lock(&self.state);
        listing.archives.push((name.clone(), bytes.clone()));
        listing.listed = Some(Listed {
            name,
            bytes,
            schema: schema.to_owned(),
            built: built.to_owned(),
        });
        checksum
    }

    /// Serves each archive one byte longer than its checksum says.
    pub fn tamper(&self, tampered: bool) {
        lock(&self.state).tampered = tampered;
    }

    /// Makes the listing answer 503, or answer again.
    pub fn fail(&self, failing: bool) {
        lock(&self.state).failing = failing;
    }

    /// The path of each request so far.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// The archive downloads so far.
    pub fn downloads(&self) -> usize {
        self.requests()
            .iter()
            .filter(|path| path.ends_with(".tar.zst"))
            .count()
    }
}

async fn answer(State(state): State<Shared>, request: Request) -> Response {
    let path = request.uri().path().replace("%3A", ":");
    let mut listing = lock(&state);
    listing.requests.push(path.clone());
    if path == LISTING {
        if listing.failing {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        let Some(listed) = &listing.listed else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let body = json!({ "status": "active", "schemaVersion": listed.schema,
            "built": listed.built, "path": listed.name,
            "checksum": format!("sha256:{}", sha256_hex(&listed.bytes)) });
        return body.to_string().into_response();
    }
    let found = path.strip_prefix("/databases/v6/").and_then(|file| {
        listing
            .archives
            .iter()
            .find(|(name, _)| name == file)
            .map(|(_, bytes)| bytes.clone())
    });
    match found {
        Some(bytes) if listing.tampered => [bytes.as_slice(), b"x"].concat().into_response(),
        Some(bytes) => bytes.into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
