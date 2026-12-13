//! A KEV and EPSS stub (Story 4.3, served with `feed_stub::serve`): the KEV catalogue and the EPSS
//! scores, whose current URL redirects to the dated file as the real one does, with publish, an
//! outage, tampered documents and a request log.

use std::{
    io::Write,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use flate2::{Compression, GzBuilder};
use serde_json::{Value, json};

use super::{TestResult, feed_stub::serve};

/// Every enrichment URL on port 1, which refuses every connection (Stories 4.3, 4.4).
pub const CLOSED: [(&str, &str); 5] = [
    (
        "ARMOURY_TEST_KEV_URL",
        "http://127.0.0.1:1/known_exploited_vulnerabilities.json",
    ),
    (
        "ARMOURY_TEST_EPSS_URL",
        "http://127.0.0.1:1/epss_scores-current.csv.gz",
    ),
    (
        "ARMOURY_TEST_CVE_LIST_URL",
        "http://127.0.0.1:1/releases/download/",
    ),
    ("ARMOURY_TEST_OSV_API_URL", "http://127.0.0.1:1/"),
    ("ARMOURY_TEST_OSV_ALL_URL", "http://127.0.0.1:1/all.zip"),
];

const KEV: &str = "/feeds/known_exploited_vulnerabilities.json";
const EPSS_CURRENT: &str = "/epss_scores-current.csv.gz";

/// How a document is served wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tamper {
    /// KEV: `count` is one more than the entries.
    CountMismatch,
    /// EPSS: the gzip stream is cut before its end.
    Truncated,
    /// EPSS: the first score is 1.2.
    OutOfRange,
}

#[derive(Default)]
struct Stub {
    /// The published catalogue.
    kev: Option<Value>,
    /// The published scores: the score date and the CSV.
    epss: Option<(String, String)>,
    tamper: Option<Tamper>,
    /// Every answer is HTTP 500.
    failing: bool,
    /// How long each answer waits after its request is recorded.
    delay: Option<Duration>,
    /// Each answer waits, after its request is recorded, until the test releases it.
    held: bool,
    /// The path of each request, in order.
    requests: Vec<String>,
}

type Shared = Arc<Mutex<Stub>>;

pub struct EnrichmentStub {
    addr: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Stub>) -> MutexGuard<'_, Stub> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A gzip of `text` with a file name and the best level, so a re-compressed copy differs.
pub fn gzip(text: &str) -> TestResult<Vec<u8>> {
    let mut encoder = GzBuilder::new()
        .filename("epss_scores.csv")
        .write(Vec::new(), Compression::best());
    encoder.write_all(text.as_bytes())?;
    Ok(encoder.finish()?)
}

/// The catalogue as served: pretty, then two spaces and a newline, which no serialiser writes, so a
/// parsed and re-written copy differs.
fn served(catalogue: &Value) -> String {
    serde_json::to_string_pretty(catalogue).unwrap_or_default() + "  \n"
}

impl EnrichmentStub {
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

    /// The `serve_env` entries that point the control plane at this stub.
    pub fn env(&self) -> [(&'static str, Option<String>); 2] {
        [
            (
                "ARMOURY_TEST_KEV_URL",
                Some(format!("http://{}{KEV}", self.addr)),
            ),
            (
                "ARMOURY_TEST_EPSS_URL",
                Some(format!("http://{}{EPSS_CURRENT}", self.addr)),
            ),
        ]
    }

    /// The bytes of the published catalogue, as served untampered.
    pub fn kev_bytes(&self) -> Vec<u8> {
        let stub = lock(&self.state);
        stub.kev
            .as_ref()
            .map(served)
            .unwrap_or_default()
            .into_bytes()
    }

    /// The bytes of the published scores, as served untampered (the gzip header has no time).
    pub fn epss_bytes(&self) -> TestResult<Vec<u8>> {
        let csv = lock(&self.state).epss.clone().map(|(_, csv)| csv);
        gzip(&csv.unwrap_or_default())
    }

    /// The dated EPSS URL that the current one redirects to.
    pub fn epss_url(&self, date: &str) -> String {
        format!("http://{}/epss_scores-{date}.csv.gz", self.addr)
    }

    /// Publishes a catalogue `version` released at `released` with `(cveID, dateAdded)` entries.
    pub fn publish_kev(&self, version: &str, released: &str, entries: &[(&str, &str)]) {
        let vulnerabilities: Vec<Value> = entries
            .iter()
            .map(|(id, added)| json!({ "cveID": id, "vendorProject": "Test", "dateAdded": added }))
            .collect();
        lock(&self.state).kev = Some(json!({
            "title": "CISA Catalog of Known Exploited Vulnerabilities",
            "catalogVersion": version, "dateReleased": released,
            "count": entries.len(), "vulnerabilities": vulnerabilities,
        }));
    }

    /// Publishes the scores of `date` (`YYYY-MM-DD`) with `(cve, epss)` rows.
    pub fn publish_epss(&self, date: &str, rows: &[(&str, &str)]) {
        let mut csv = format!(
            "#model_version:v2026.06.15,score_date:{date}T12:00:20Z\ncve,epss,percentile\n"
        );
        for (id, value) in rows {
            csv.push_str(&format!("{id},{value},0.5\n"));
        }
        lock(&self.state).epss = Some((date.to_owned(), csv));
    }

    pub fn tamper(&self, tamper: Option<Tamper>) {
        lock(&self.state).tamper = tamper;
    }

    pub fn fail(&self, failing: bool) {
        lock(&self.state).failing = failing;
    }

    pub fn delay(&self, delay: Option<Duration>) {
        lock(&self.state).delay = delay;
    }

    pub fn hold(&self, held: bool) {
        lock(&self.state).held = held;
    }

    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }
}

async fn answer(State(state): State<Shared>, request: Request) -> Response {
    let path = request.uri().path().to_owned();
    let delay = {
        let mut stub = lock(&state);
        stub.requests.push(path.clone());
        stub.delay
    };
    if let Some(delay) = delay {
        tokio::time::sleep(delay).await;
    }
    while lock(&state).held {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let stub = lock(&state);
    if stub.failing {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if path == KEV {
        let Some(mut catalogue) = stub.kev.clone() else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if stub.tamper == Some(Tamper::CountMismatch) {
            catalogue["count"] = json!(catalogue["count"].as_u64().unwrap_or_default() + 1);
        }
        return served(&catalogue).into_response();
    }
    let Some((date, csv)) = stub.epss.clone() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let dated = format!("/epss_scores-{date}.csv.gz");
    if path == EPSS_CURRENT {
        return (StatusCode::FOUND, [(header::LOCATION, dated)]).into_response();
    }
    if path != dated {
        return StatusCode::NOT_FOUND.into_response();
    }
    let csv = if stub.tamper == Some(Tamper::OutOfRange) {
        out_of_range(&csv)
    } else {
        csv
    };
    let Ok(mut bytes) = gzip(&csv) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if stub.tamper == Some(Tamper::Truncated) {
        bytes.truncate(bytes.len() - 9);
    }
    bytes.into_response()
}

/// The CSV with the first score's value set to 1.2.
fn out_of_range(csv: &str) -> String {
    let mut lines: Vec<String> = csv.lines().map(str::to_owned).collect();
    if let Some(row) = lines.get_mut(2) {
        let fields: Vec<&str> = row.split(',').collect();
        if let [id, _, percentile] = fields.as_slice() {
            *row = format!("{id},1.2,{percentile}");
        }
    }
    lines.join("\n") + "\n"
}
