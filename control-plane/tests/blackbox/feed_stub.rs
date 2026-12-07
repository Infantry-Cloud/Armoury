//! A local package feed stub (an axum router on its own thread and runtime, DW-59): an npm registry
//! (abbreviated packument, scope search) and a PyPI simple index (PEP 691 JSON), optionally behind
//! Basic. The archives live on a second origin, or on the feed's own behind its Basic check.
//! It is a test double, not an oracle: the assertions stay in the test files.

use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::{
    TestResult,
    feed_archives::{integrity, npm_tarball, sha256_hex, sha512_hex},
};

/// One request as the stub saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logged {
    /// `feed` or `files`.
    pub origin: &'static str,
    /// The path and query, as sent.
    pub target: String,
    pub authorized: bool,
}

#[derive(Default)]
struct Feed {
    /// The `Authorization` value the feed origin requires; None: anonymous.
    basic: Option<String>,
    search: bool,
    /// The origin the archive URLs name: the files origin, or the feed's own.
    files: String,
    tampered: bool,
    /// npm tarballs per name and version.
    npm: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    /// PyPI files per normalised project and file name.
    pypi: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    requests: Vec<Logged>,
}

type Shared = Arc<Mutex<Feed>>;

pub struct FeedStub {
    feed: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Feed>) -> MutexGuard<'_, Feed> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Serves `router` on `listener` from its own thread: the tests' blocking HTTP calls would stall a
/// stub on their own runtime. `file_feed.rs` serves with it too.
pub fn serve(listener: TcpListener, router: Router) -> TestResult {
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    std::thread::spawn(move || {
        runtime.block_on(async move {
            if let Ok(listener) = tokio::net::TcpListener::from_std(listener) {
                let _ = axum::serve(listener, router).await;
            }
        });
    });
    Ok(())
}

impl FeedStub {
    /// Starts the feed and files origins; `basic` is the user and password the feed requires.
    pub fn start(basic: Option<(&str, &str)>) -> TestResult<Self> {
        let feed = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let files = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let state = Arc::new(Mutex::new(Feed {
            basic: basic.map(|(user, password)| {
                format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
            }),
            search: true,
            files: format!("http://{}", files.local_addr()?),
            ..Feed::default()
        }));
        let addr = feed.local_addr()?;
        let router = |origin: &'static str| {
            Router::new()
                .fallback(move |state: State<Shared>, request: Request| {
                    answer(state, origin, request)
                })
                .with_state(Arc::clone(&state))
        };
        serve(feed, router("feed"))?;
        serve(files, router("files"))?;
        Ok(Self { feed: addr, state })
    }

    pub fn npm_url(&self) -> String {
        format!("http://{}/npm", self.feed)
    }

    pub fn pypi_url(&self) -> String {
        format!("http://{}/simple", self.feed)
    }

    /// Publishes an npm version without a lock file; gives its artifact digest.
    pub fn publish_npm(&self, name: &str, version: &str) -> TestResult<String> {
        let tarball = npm_tarball(name, version)?;
        let digest = format!("sha512:{}", sha512_hex(&tarball));
        lock(&self.state)
            .npm
            .entry(name.to_owned())
            .or_default()
            .insert(version.to_owned(), tarball);
        Ok(digest)
    }

    /// Publishes a PyPI file; gives its artifact digest.
    pub fn publish_pypi(&self, project: &str, (filename, bytes): (String, Vec<u8>)) -> String {
        let digest = format!("sha256:{}", sha256_hex(&bytes));
        lock(&self.state)
            .pypi
            .entry(project.to_ascii_lowercase())
            .or_default()
            .insert(filename, bytes);
        digest
    }

    /// Archives are served one byte longer than their checksums say.
    pub fn tamper(&self) {
        lock(&self.state).tampered = true;
    }

    /// Archive URLs name the feed's own origin, behind its Basic check.
    pub fn archives_on_feed(&self) {
        lock(&self.state).files = format!("http://{}", self.feed);
    }

    /// The search endpoint answers 404, as on a mirror without it.
    pub fn without_search(&self) {
        lock(&self.state).search = false;
    }

    pub fn requests(&self) -> Vec<Logged> {
        lock(&self.state).requests.clone()
    }
}

async fn answer(State(state): State<Shared>, origin: &'static str, request: Request) -> Response {
    let authorization = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let target = request
        .uri()
        .path_and_query()
        .map(ToString::to_string)
        .unwrap_or_default();
    let mut feed = lock(&state);
    feed.requests.push(Logged {
        origin,
        target: target.clone(),
        authorized: authorization.is_some(),
    });
    if origin == "files" {
        return archive(&feed, &target);
    }
    if feed.basic.is_some() && authorization != feed.basic {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, r#"Basic realm="feed""#)],
            "unauthorized",
        )
            .into_response();
    }
    if target.starts_with("/tarballs/") || target.starts_with("/files/") {
        return archive(&feed, &target);
    }
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    if path == "/npm/-/v1/search" {
        return search(&feed, query);
    }
    if let Some(name) = path.strip_prefix("/npm/") {
        return packument(&feed, &name.replace("%2F", "/"));
    }
    if let Some(project) = path
        .strip_prefix("/simple/")
        .and_then(|rest| rest.strip_suffix('/'))
    {
        return project_page(&feed, project);
    }
    StatusCode::NOT_FOUND.into_response()
}

fn json_answer(content_type: &'static str, body: serde_json::Value) -> Response {
    ([(header::CONTENT_TYPE, content_type)], body.to_string()).into_response()
}

fn packument(feed: &Feed, name: &str) -> Response {
    let Some(versions) = feed.npm.get(name) else {
        return (StatusCode::NOT_FOUND, r#"{"error":"Not found"}"#).into_response();
    };
    let manifests: serde_json::Map<String, serde_json::Value> = versions
        .iter()
        .map(|(version, tarball)| {
            let url = format!("{}/tarballs/{name}/-/{version}.tgz", feed.files);
            let dist = json!({ "tarball": url, "integrity": integrity(tarball) });
            (
                version.clone(),
                json!({ "name": name, "version": version, "dist": dist }),
            )
        })
        .collect();
    let latest = versions.keys().last().cloned().unwrap_or_default();
    json_answer(
        "application/vnd.npm.install-v1+json",
        json!({ "name": name, "dist-tags": { "latest": latest }, "versions": manifests }),
    )
}

/// `text=scope:<scope>` with `size` and `from`, as the npm registry pages it.
fn search(feed: &Feed, query: &str) -> Response {
    if !feed.search {
        return StatusCode::NOT_FOUND.into_response();
    }
    let params: BTreeMap<String, String> = reqwest::Url::parse(&format!("http://stub/?{query}"))
        .map(|url| url.query_pairs().into_owned().collect())
        .unwrap_or_default();
    let scope = params
        .get("text")
        .and_then(|text| text.strip_prefix("scope:"));
    let prefix = format!("@{}/", scope.unwrap_or_default());
    let names: Vec<&String> = feed
        .npm
        .keys()
        .filter(|name| name.starts_with(&prefix))
        .collect();
    let number = |key: &str, default: usize| {
        params
            .get(key)
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let (from, size) = (number("from", 0), number("size", 20));
    let objects: Vec<_> = names
        .iter()
        .skip(from)
        .take(size)
        .map(|name| json!({ "package": { "name": name } }))
        .collect();
    json_answer(
        "application/json",
        json!({ "objects": objects, "total": names.len() }),
    )
}

fn project_page(feed: &Feed, project: &str) -> Response {
    let Some(files) = feed.pypi.get(project) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let files: Vec<_> = files
        .iter()
        .map(|(filename, bytes)| {
            json!({ "filename": filename, "url": format!("{}/files/{filename}", feed.files),
                "hashes": { "sha256": sha256_hex(bytes) } })
        })
        .collect();
    json_answer(
        "application/vnd.pypi.simple.v1+json",
        json!({ "meta": { "api-version": "1.0" }, "name": project, "files": files }),
    )
}

fn archive(feed: &Feed, target: &str) -> Response {
    let found = if let Some(rest) = target.strip_prefix("/tarballs/") {
        rest.rsplit_once("/-/").and_then(|(name, file)| {
            let version = file.strip_suffix(".tgz")?;
            feed.npm.get(name)?.get(version)
        })
    } else if let Some(filename) = target.strip_prefix("/files/") {
        feed.pypi.values().find_map(|files| files.get(filename))
    } else {
        None
    };
    match found {
        Some(bytes) if feed.tampered => [bytes.as_slice(), b"x"].concat().into_response(),
        Some(bytes) => bytes.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
