//! A static-file feed stub (axum, served as `feed_stub.rs` serves, DW-59) for the protocols that
//! are plain files: a Maven repository with folder listings, a Cargo sparse index and a Go module
//! proxy, optionally behind Basic. It is a test double, not an oracle: assertions stay in tests.

use std::{
    collections::{BTreeMap, BTreeSet},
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
    feed_archives::{sha1_hex, sha256_hex},
    feed_stub::{Logged, serve},
};

/// What a Maven version publishes: a JAR, or only a POM.
pub enum MavenFile {
    Jar(Vec<u8>),
    Pom(Vec<u8>),
}

#[derive(Default)]
struct Files {
    basic: Option<String>,
    /// Folder paths answer 404 instead of a listing, as on a repository without browsing.
    listing: bool,
    files: BTreeMap<String, Vec<u8>>,
    requests: Vec<Logged>,
}

type Shared = Arc<Mutex<Files>>;

pub struct FileFeed {
    addr: SocketAddr,
    state: Shared,
}

fn lock(state: &Mutex<Files>) -> MutexGuard<'_, Files> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The Go proxy's case encoding.
fn escape(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_ascii_uppercase() {
                format!("!{}", character.to_ascii_lowercase())
            } else {
                character.to_string()
            }
        })
        .collect()
}

impl FileFeed {
    /// Starts the feed; `basic` is the user and password it requires.
    pub fn start(basic: Option<(&str, &str)>) -> TestResult<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(Files {
            basic: basic.map(|(user, password)| {
                format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
            }),
            listing: true,
            ..Files::default()
        }));
        let router = Router::new()
            .fallback(answer)
            .with_state(Arc::clone(&state));
        serve(listener, router)?;
        let feed = Self { addr, state };
        let config = json!({ "dl": format!("{}/crates", feed.cargo_url()) });
        feed.put("/cargo/config.json", config.to_string().into_bytes());
        Ok(feed)
    }

    pub fn maven_url(&self) -> String {
        format!("http://{}/maven2", self.addr)
    }

    pub fn cargo_url(&self) -> String {
        format!("http://{}/cargo", self.addr)
    }

    pub fn go_url(&self) -> String {
        format!("http://{}/go", self.addr)
    }

    fn put(&self, path: &str, bytes: Vec<u8>) {
        lock(&self.state).files.insert(path.to_owned(), bytes);
    }

    /// Publishes a Maven version and its `maven-metadata.xml`; gives its artifact digest.
    pub fn publish_maven(
        &self,
        group: &str,
        artifact: &str,
        version: &str,
        file: MavenFile,
    ) -> String {
        let folder = format!("/maven2/{}/{artifact}", group.replace('.', "/"));
        let (extension, bytes) = match file {
            MavenFile::Jar(bytes) => ("jar", bytes),
            MavenFile::Pom(bytes) => ("pom", bytes),
        };
        let sha1 = sha1_hex(&bytes);
        let file = format!("{folder}/{version}/{artifact}-{version}.{extension}");
        self.put(&format!("{file}.sha1"), sha1.clone().into_bytes());
        self.put(&file, bytes);
        let mut state = lock(&self.state);
        let prefix = format!("{folder}/");
        let versions: BTreeSet<String> = state
            .files
            .keys()
            .filter_map(|path| {
                path.strip_prefix(&prefix)?
                    .split_once('/')
                    .map(|(v, _)| v.to_owned())
            })
            .collect();
        let listed: String = versions
            .iter()
            .map(|version| format!("<version>{version}</version>"))
            .collect();
        let metadata = format!(
            "<?xml version=\"1.0\"?><metadata><groupId>{group}</groupId><artifactId>{artifact}</artifactId>\
             <versioning><versions>{listed}</versions></versioning></metadata>"
        );
        state.files.insert(
            format!("{folder}/maven-metadata.xml"),
            metadata.into_bytes(),
        );
        format!("sha1:{sha1}")
    }

    /// Publishes a crate version: its index line and its `.crate`; gives its artifact digest.
    pub fn publish_cargo(&self, name: &str, version: &str, bytes: Vec<u8>) -> String {
        let cksum = sha256_hex(&bytes);
        let lower = name.to_ascii_lowercase();
        let prefix = match lower.len() {
            1 | 2 => lower.len().to_string(),
            3 => format!("3/{}", &lower[..1]),
            _ => format!("{}/{}", &lower[..2], &lower[2..4]),
        };
        let line = json!({ "name": name, "vers": version, "deps": [], "cksum": cksum,
            "features": {}, "yanked": false });
        self.put(&format!("/cargo/crates/{name}/{version}/download"), bytes);
        let mut state = lock(&self.state);
        let index = state
            .files
            .entry(format!("/cargo/{prefix}/{lower}"))
            .or_default();
        index.extend_from_slice(format!("{line}\n").as_bytes());
        format!("sha256:{cksum}")
    }

    /// Publishes a Go module version: its zip and `@v/list` line; gives its artifact digest.
    pub fn publish_go(&self, module: &str, version: &str, zip: Vec<u8>) -> String {
        let digest = format!("sha256:{}", sha256_hex(&zip));
        let folder = format!("/go/{}/@v", escape(module));
        self.put(&format!("{folder}/{}.zip", escape(version)), zip);
        let mut state = lock(&self.state);
        let list = state.files.entry(format!("{folder}/list")).or_default();
        list.extend_from_slice(format!("{version}\n").as_bytes());
        digest
    }

    /// Folder paths answer 404, as on a Maven repository without browsing.
    pub fn without_listing(&self) {
        lock(&self.state).listing = false;
    }

    pub fn requests(&self) -> Vec<Logged> {
        lock(&self.state).requests.clone()
    }

    /// How many requests asked for `path`.
    pub fn asked(&self, path: &str) -> usize {
        self.requests()
            .iter()
            .filter(|logged| logged.target == path)
            .count()
    }
}

async fn answer(State(state): State<Shared>, request: Request) -> Response {
    let authorization = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let path = request.uri().path().to_owned();
    let mut files = lock(&state);
    files.requests.push(Logged {
        origin: "feed",
        target: path.clone(),
        authorized: authorization.is_some(),
    });
    if files.basic.is_some() && authorization != files.basic {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, r#"Basic realm="feed""#)],
            "unauthorized",
        )
            .into_response();
    }
    if let Some(bytes) = files.files.get(&path) {
        return bytes.clone().into_response();
    }
    if path.ends_with('/') && files.listing {
        let children: BTreeSet<&str> = files
            .files
            .keys()
            .filter_map(|file| file.strip_prefix(&path)?.split_inclusive('/').next())
            .collect();
        if !children.is_empty() {
            let links: String = children
                .iter()
                .map(|child| format!("<a href=\"{child}\">{child}</a>\n"))
                .collect();
            let html = format!("<html><body><a href=\"../\">../</a>\n{links}</body></html>");
            return ([(header::CONTENT_TYPE, "text/html")], html).into_response();
        }
    }
    // proxy.golang.org answers 410 for a module or version it does not have.
    if path.starts_with("/go/") {
        return StatusCode::GONE.into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}
