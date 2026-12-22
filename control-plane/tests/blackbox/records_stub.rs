//! A CVE List and OSV stub (Story 4.4, served with `feed_stub::serve`): the release assets (baselines,
//! end-of-day deltas, 404 until published), the OSV querybatch and vulns API and `all.zip`, with an
//! outage, tampered documents and a request log.

use std::{
    collections::{BTreeMap, BTreeSet},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use zip::CompressionMethod;

use super::{TestResult, feed_stub::serve, records_zip::zip_of};

const RELEASES: &str = "/releases/download/";
const OSV: &str = "/osv/";
const OSV_ALL: &str = "/osv-all/all.zip";
const SECOND_PAGE: &str = "page-2";
/// The fewest records a baseline may hold (`enrichment::cve::BASELINE_MINIMUM`).
pub const BASELINE_MINIMUM: usize = 100_000;

/// How a document is served wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tamper {
    /// Every zip is cut in half.
    Truncated,
    /// Every OSV record's `modified` is not a time, in a querybatch answer too.
    BadModified,
    /// Every OSV record's `id` is `../outside`, in a querybatch answer too.
    UnsafeId,
    /// `all.zip` holds its first record twice, as two members.
    Repeated,
}

#[derive(Default)]
struct Stub {
    /// Release asset path (below `RELEASES`) to its bytes.
    assets: BTreeMap<String, Vec<u8>>,
    /// OSV ID to its record.
    osv: BTreeMap<String, Value>,
    /// OSV IDs listed for each querybatch query, by the query's JSON (without a page token).
    listed: BTreeMap<String, Vec<String>>,
    /// OSV IDs listed on a query's second page, which its first answer's token asks for.
    second_page: BTreeMap<String, Vec<String>>,
    /// Every tampering on, together.
    tamper: Vec<Tamper>,
    failing: bool,
    /// Release asset paths that answer HTTP 500.
    failing_assets: BTreeSet<String>,
    /// Each request: its method, path and body.
    requests: Vec<(String, String, String)>,
}

type Shared = Arc<Mutex<Stub>>;

pub struct RecordsStub {
    addr: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Stub>) -> MutexGuard<'_, Stub> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A CVE record of the CNA's `description`, `PUBLISHED`, with one CVSS 3.1 `score` when given.
pub fn cve_record(id: &str, description: &str, score: Option<f64>) -> Value {
    let metrics: Vec<Value> = score
        .map(|score| {
            json!({ "cvssV3_1": { "version": "3.1", "baseScore": score,
                "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H" } })
        })
        .into_iter()
        .collect();
    json!({
        "dataType": "CVE_RECORD", "dataVersion": "5.1",
        "cveMetadata": { "cveId": id, "state": "PUBLISHED", "assignerShortName": "testcna",
            "assignerOrgId": "00000000-0000-4000-8000-000000000001",
            "dateUpdated": "2026-12-01T10:00:00.000Z" },
        "containers": { "cna": {
            "descriptions": [{ "lang": "en", "value": description }],
            "metrics": metrics,
            "affected": [{ "vendor": "Test", "product": "lib", "versions": [{ "version": "1.0.0", "status": "affected" }] }]
        } }
    })
}

/// An OSV record of `id` modified at `modified`, with its aliases and one CVSS v3 severity.
pub fn osv_record(id: &str, modified: &str, aliases: &[&str], summary: &str) -> Value {
    json!({
        "id": id, "modified": modified, "aliases": aliases, "summary": summary,
        "details": "Details.",
        "severity": [{ "type": "CVSS_V3", "score": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H" }],
        "affected": [{ "package": { "ecosystem": "npm", "name": "lib" },
            "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "1.0.1" }] }],
            "versions": ["1.0.0"] }]
    })
}

/// An OSV record as the vulns API serves it: with a space after the first `{`, which no serialiser
/// writes, so a parsed and re-written copy differs.
pub fn osv_as_served(record: &Value) -> String {
    let text = record.to_string();
    match text.strip_prefix('{') {
        Some(rest) => format!("{{ {rest}"),
        None => text,
    }
}

impl RecordsStub {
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
    pub fn env(&self) -> [(&'static str, Option<String>); 3] {
        let at = |path: &str| Some(format!("http://{}{path}", self.addr));
        [
            ("ARMOURY_TEST_CVE_LIST_URL", at(RELEASES)),
            ("ARMOURY_TEST_OSV_API_URL", at(OSV)),
            ("ARMOURY_TEST_OSV_ALL_URL", at(OSV_ALL)),
        ]
    }

    pub fn baseline_url(&self, day: &str) -> String {
        self.baseline_url_in(&format!("cve_{day}_0000Z"), day)
    }

    /// The URL of the baseline of `day` in the release `tag`.
    pub fn baseline_url_in(&self, tag: &str, day: &str) -> String {
        format!("http://{}{RELEASES}{}", self.addr, baseline_path(tag, day))
    }

    /// Publishes the baseline of `day` (`YYYY-MM-DD`) in its `cve_<day>_0000Z` release.
    pub fn publish_baseline(&self, day: &str, bytes: Vec<u8>) {
        self.publish_baseline_in(&format!("cve_{day}_0000Z"), day, bytes);
    }

    /// Publishes the baseline of `day` in the release `tag`, as the CVE List sometimes does (DW-178).
    pub fn publish_baseline_in(&self, tag: &str, day: &str, bytes: Vec<u8>) {
        lock(&self.state)
            .assets
            .insert(baseline_path(tag, day), bytes);
    }

    /// Publishes the end-of-day delta of `day`.
    pub fn publish_delta(&self, day: &str, bytes: Vec<u8>) {
        lock(&self.state).assets.insert(delta_path(day), bytes);
    }

    /// The bytes of the end-of-day delta of `day`, as served untampered.
    pub fn delta_bytes(&self, day: &str) -> Vec<u8> {
        let stub = lock(&self.state);
        stub.assets
            .get(&delta_path(day))
            .cloned()
            .unwrap_or_default()
    }

    /// Withdraws the end-of-day delta of `day`: it answers 404 again.
    pub fn withdraw_delta(&self, day: &str) {
        lock(&self.state).assets.remove(&delta_path(day));
    }

    /// Publishes an OSV record, listed for each querybatch query in `listed_for`.
    pub fn publish_osv(&self, record: Value, listed_for: &[Value]) {
        let id = record["id"].as_str().unwrap_or_default().to_owned();
        let mut stub = lock(&self.state);
        for query in listed_for {
            stub.listed
                .entry(query.to_string())
                .or_default()
                .push(id.clone());
        }
        stub.osv.insert(id, record);
    }

    /// Publishes OSV records that no query lists, in one step: a server that polls the mirror gets all
    /// of them in one snapshot.
    pub fn publish_osv_together(&self, records: impl IntoIterator<Item = Value>) {
        let mut stub = lock(&self.state);
        for record in records {
            let id = record["id"].as_str().unwrap_or_default().to_owned();
            stub.osv.insert(id, record);
        }
    }

    /// Publishes an OSV record on the second page of the querybatch `query`.
    pub fn publish_osv_on_second_page(&self, record: Value, query: &Value) {
        let id = record["id"].as_str().unwrap_or_default().to_owned();
        let mut stub = lock(&self.state);
        stub.second_page
            .entry(query.to_string())
            .or_default()
            .push(id.clone());
        stub.osv.insert(id, record);
    }

    /// Adds `tamper` to those on; None turns them all off.
    pub fn tamper(&self, tamper: Option<Tamper>) {
        let mut stub = lock(&self.state);
        match tamper {
            Some(tamper) => stub.tamper.push(tamper),
            None => stub.tamper.clear(),
        }
    }

    pub fn fail(&self, failing: bool) {
        lock(&self.state).failing = failing;
    }

    /// The baseline of `day` in `cve_<day>_0000Z` answers HTTP 500 while `failing`; every other path is
    /// unchanged.
    pub fn fail_baseline(&self, day: &str, failing: bool) {
        let path = baseline_path(&format!("cve_{day}_0000Z"), day);
        let mut stub = lock(&self.state);
        if failing {
            stub.failing_assets.insert(path);
        } else {
            stub.failing_assets.remove(&path);
        }
    }

    /// Each request as `METHOD path`.
    pub fn requests(&self) -> Vec<String> {
        let stub = lock(&self.state);
        stub.requests
            .iter()
            .map(|(method, path, _)| format!("{method} {path}"))
            .collect()
    }

    /// Each request in full, as `METHOD path body` (Story 4.12: what left the instance).
    pub fn request_texts(&self) -> Vec<String> {
        let stub = lock(&self.state);
        stub.requests
            .iter()
            .map(|(method, path, body)| format!("{method} {path} {body}"))
            .collect()
    }

    /// The queries of every querybatch request.
    pub fn queries(&self) -> Vec<Value> {
        let stub = lock(&self.state);
        stub.requests
            .iter()
            .filter(|(_, path, _)| path.ends_with("/querybatch"))
            .filter_map(|(_, _, body)| serde_json::from_str::<Value>(body).ok())
            .flat_map(|body| body["queries"].as_array().cloned().unwrap_or_default())
            .collect()
    }
}

fn delta_path(day: &str) -> String {
    format!("cve_{day}_at_end_of_day/{day}_delta_CVEs_at_end_of_day.zip")
}

fn baseline_path(tag: &str, day: &str) -> String {
    format!("{tag}/{day}_all_CVEs_at_midnight.zip.zip")
}

async fn answer(State(state): State<Shared>, request: Request) -> Response {
    let method = request.method().to_string();
    let path = request.uri().path().to_owned();
    let body = axum::body::to_bytes(request.into_body(), 1 << 20)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let mut stub = lock(&state);
    stub.requests.push((method, path.clone(), body.clone()));
    if stub.failing {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let tamper = stub.tamper.clone();
    let cut = |mut bytes: Vec<u8>| {
        if tamper.contains(&Tamper::Truncated) {
            bytes.truncate(bytes.len() / 2);
        }
        bytes.into_response()
    };
    let record = |record: &Value| {
        let mut record = record.clone();
        if tamper.contains(&Tamper::BadModified) {
            record["modified"] = json!("yesterday");
        }
        if tamper.contains(&Tamper::UnsafeId) {
            record["id"] = json!("../outside");
        }
        record
    };
    if let Some(asset) = path.strip_prefix(RELEASES) {
        if stub.failing_assets.contains(asset) {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        return match stub.assets.get(asset) {
            Some(bytes) => cut(bytes.clone()),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    if path == OSV_ALL {
        let mut members: Vec<(String, Vec<u8>)> = stub
            .osv
            .iter()
            .map(|(id, value)| (format!("{id}.json"), record(value).to_string().into_bytes()))
            .collect();
        if let Some((name, bytes)) = members.first().cloned()
            && tamper.contains(&Tamper::Repeated)
        {
            members.push((format!("again-{name}"), bytes));
        }
        return match zip_of(&members, CompressionMethod::Deflated) {
            Ok(bytes) => cut(bytes),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    if path == format!("{OSV}v1/querybatch") {
        let queries: Vec<Value> = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|body| body["queries"].as_array().cloned())
            .unwrap_or_default();
        let results: Vec<Value> = queries
            .iter()
            .map(|query| {
                let mut query = query.clone();
                let token = query
                    .as_object_mut()
                    .and_then(|query| query.remove("page_token"));
                let key = query.to_string();
                let second = token.is_some_and(|token| token == SECOND_PAGE);
                let page = if second {
                    &stub.second_page
                } else {
                    &stub.listed
                };
                let next = !second && stub.second_page.contains_key(&key);
                let vulns: Vec<Value> = page
                    .get(&key)
                    .into_iter()
                    .flatten()
                    .filter_map(|id| stub.osv.get(id))
                    .map(|found| {
                        let found = record(found);
                        json!({ "id": found["id"], "modified": found["modified"] })
                    })
                    .collect();
                match (vulns.is_empty(), next) {
                    (_, true) => json!({ "vulns": vulns, "next_page_token": SECOND_PAGE }),
                    (true, false) => json!({}),
                    (false, false) => json!({ "vulns": vulns }),
                }
            })
            .collect();
        return json!({ "results": results }).to_string().into_response();
    }
    if let Some(id) = path.strip_prefix(&format!("{OSV}v1/vulns/")) {
        return match stub.osv.get(id) {
            Some(found) => osv_as_served(&record(found)).into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    StatusCode::NOT_FOUND.into_response()
}
