//! A local stub of a container registry (distribution API) and the Docker Hub listing API: Basic
//! or Bearer challenges, `_catalog` with `n`, `last` and `Link`, `tags/list` and manifest `HEAD`;
//! `registry_image` serves the manifests and blobs of real images for Syft, `registry_push` takes
//! the pushes of the real cosign.
//!
//! It is a test double, not an oracle: the assertions stay in the test files.

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::{registry_image, registry_push};

/// How the registry fails once its page budget is spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Catalog and token requests get no answer (a closed connection).
    Unreachable,
    /// The token service refuses the credentials, as after a password change.
    Refused,
    /// The catalog answers 500 with a body that echoes the password and the Authorization header.
    Echo,
}

/// How the stub asks for credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    Anonymous,
    /// `WWW-Authenticate: Basic`; requests carry the user name and password.
    Basic,
    /// `WWW-Authenticate: Bearer`; `/token` swaps the Basic credentials for a token.
    Bearer,
}

struct State {
    auth: Auth,
    user: String,
    password: String,
    /// None: no `_catalog` endpoint (404).
    catalog: Option<Vec<String>>,
    /// Tags per repository as (tag, digest).
    tags: BTreeMap<String, Vec<(String, String)>>,
    /// Catalog pages answered with 200 so far.
    served_pages: usize,
    /// After this many catalog pages, the fault applies.
    fail_after: Option<(usize, Fault)>,
    /// How long each `tags/list` answer waits, so an enumeration takes a while.
    tags_delay: Duration,
    /// Read paths (after `/v2/`) that answer 500, as a registry with a broken store.
    broken: Option<fn(&str) -> bool>,
    /// Real images; a tag of another digest answers `{}`.
    images: registry_image::Served,
    uploads: registry_push::Uploads,
    requests: Vec<String>,
}

pub struct RegistryStub {
    addr: SocketAddr,
    state: Arc<Mutex<State>>,
}

pub const TOKEN: &str = "stub-registry-token";

/// A digest made from one hex character.
pub fn digest(hex: char) -> String {
    format!("sha256:{}", hex.to_string().repeat(64))
}

impl RegistryStub {
    /// Starts a stub without credentials; its unused password is made at run time (CodeQL).
    pub fn anonymous() -> std::io::Result<Self> {
        Self::start(Auth::Anonymous, "", &super::secret())
    }

    /// Starts the stub; the thread ends with the test process.
    pub fn start(auth: Auth, user: &str, password: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(State {
            auth,
            user: user.to_owned(),
            password: password.to_owned(),
            catalog: Some(Vec::new()),
            tags: BTreeMap::new(),
            served_pages: 0,
            fail_after: None,
            tags_delay: Duration::ZERO,
            broken: None,
            images: registry_image::Served::default(),
            uploads: registry_push::Uploads::default(),
            requests: Vec::new(),
        }));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || {
                    // A broken request must not stop the stub; the test sees the missing answer.
                    let _ = answer(stream, addr, &shared);
                });
            }
        });
        Ok(Self { addr, state })
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Adds a repository with its tags; it is in the catalog too.
    pub fn repository(&self, name: &str, tags: &[(&str, String)]) {
        let mut state = lock(&self.state);
        let tags = tags
            .iter()
            .map(|(tag, digest)| ((*tag).to_owned(), digest.clone()));
        state.tags.insert(name.to_owned(), tags.collect());
        if let Some(catalog) = &mut state.catalog {
            catalog.push(name.to_owned());
            catalog.sort();
            catalog.dedup();
        }
    }

    /// Serves `image` and tags it in `repository` (added to the catalog when new).
    pub fn image(&self, repository: &str, tag: &str, image: &registry_image::Image) {
        let mut state = lock(&self.state);
        state.images.add(image);
        let tags = state.tags.entry(repository.to_owned()).or_default();
        tags.retain(|(name, _)| name != tag);
        tags.push((tag.to_owned(), image.digest.clone()));
        if let Some(catalog) = &mut state.catalog
            && !catalog.iter().any(|name| name == repository)
        {
            catalog.push(repository.to_owned());
            catalog.sort();
        }
    }

    /// Removes `tag` from `repository`; a digest without a tag is no longer listed.
    pub fn untag(&self, repository: &str, tag: &str) {
        if let Some(tags) = lock(&self.state).tags.get_mut(repository) {
            tags.retain(|(name, _)| name != tag);
        }
    }

    /// Deletes `repository`: gone from the catalog, and its tags list answers 404.
    pub fn remove_repository(&self, repository: &str) {
        let mut state = lock(&self.state);
        state.tags.remove(repository);
        if let Some(catalog) = &mut state.catalog {
            catalog.retain(|name| name != repository);
        }
    }

    /// Catalog names without tags, so a catalog has many pages cheaply.
    pub fn empty_repositories(&self, names: impl IntoIterator<Item = String>) {
        let mut state = lock(&self.state);
        if let Some(catalog) = &mut state.catalog {
            catalog.extend(names);
            catalog.sort();
            catalog.dedup();
        }
    }

    /// The registry's password changes, as after a credential rotation.
    pub fn set_password(&self, password: &str) {
        password.clone_into(&mut lock(&self.state).password);
    }

    pub fn without_catalog(&self) {
        lock(&self.state).catalog = None;
    }

    /// After `pages` more catalog pages, the registry fails with `fault`.
    pub fn fail_after(&self, pages: usize, fault: Fault) {
        let mut state = lock(&self.state);
        state.fail_after = Some((state.served_pages + pages, fault));
    }

    /// Each `tags/list` answer waits `delay` from now on.
    pub fn slow_tags(&self, delay: Duration) {
        lock(&self.state).tags_delay = delay;
    }

    /// Each `GET` or `HEAD` whose path after `/v2/` matches `broken` answers 500 from now on.
    pub fn break_reads(&self, broken: fn(&str) -> bool) {
        lock(&self.state).broken = Some(broken);
    }

    pub fn recover(&self) {
        let mut state = lock(&self.state);
        (state.fail_after, state.broken) = (None, None);
    }

    /// Every request line so far.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// The tags of `repository` as (tag, digest), pushed ones included.
    pub fn tags_of(&self, repository: &str) -> Vec<(String, String)> {
        let state = lock(&self.state);
        state.tags.get(repository).cloned().unwrap_or_default()
    }

    /// The address as an image reference names it: `127.0.0.1:<port>`.
    pub fn authority(&self) -> String {
        self.addr.to_string()
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct Reply {
    pub status: &'static str,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub(super) fn reply(status: &'static str, body: String) -> Reply {
    Reply {
        status,
        headers: Vec::new(),
        body: body.into_bytes(),
    }
}

fn answer(stream: TcpStream, addr: SocketAddr, state: &Mutex<State>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut stream = stream;
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let (mut length, mut authorization) = (0_usize, String::new());
    let (mut content_type, mut chunked) = (String::new(), false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or_default();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "authorization" => value.trim().clone_into(&mut authorization),
            "content-type" => value.trim().clone_into(&mut content_type),
            "transfer-encoding" => chunked = value.trim().eq_ignore_ascii_case("chunked"),
            _ => {}
        }
    }
    let mut body = Vec::new();
    if chunked {
        body = registry_push::chunked(&mut reader)?;
    } else {
        reader.by_ref().take(length as u64).read_to_end(&mut body)?;
    }
    let written = Written { content_type, body };

    if target.contains("/tags/list") {
        let delay = lock(state).tags_delay;
        std::thread::sleep(delay);
    }
    let Some(reply) = route(&method, &target, &authorization, written, addr, state) else {
        // Unreachable: close without an answer.
        return Ok(());
    };
    let typed = reply
        .headers
        .iter()
        .any(|(name, _)| *name == "Content-Type");
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    if !typed {
        head.push_str("Content-Type: application/json\r\n");
    }
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    write!(stream, "{head}\r\n")?;
    if method != "HEAD" {
        stream.write_all(&reply.body)?;
    }
    Ok(())
}

/// What a request carries besides its line and its credentials.
struct Written {
    content_type: String,
    body: Vec<u8>,
}

fn route(
    method: &str,
    target: &str,
    authorization: &str,
    written: Written,
    addr: SocketAddr,
    state: &Mutex<State>,
) -> Option<Reply> {
    let mut state = lock(state);
    state.requests.push(format!("{method} {target}"));
    let path = target.split('?').next().unwrap_or_default();
    let params: Vec<(String, String)> = reqwest::Url::parse(&format!("http://stub{target}"))
        .map(|url| {
            url.query_pairs()
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect()
        })
        .unwrap_or_default();
    let param = |name: &str| {
        params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let basic = format!(
        "Basic {}",
        STANDARD.encode(format!("{}:{}", state.user, state.password))
    );
    let fault = state
        .fail_after
        .filter(|(after, _)| state.served_pages >= *after)
        .map(|(_, fault)| fault);
    if path == "/token" {
        if fault == Some(Fault::Unreachable) {
            return None;
        }
        if authorization != basic || fault == Some(Fault::Refused) {
            return Some(reply("401 Unauthorized", String::new()));
        }
        return Some(reply("200 OK", json!({ "token": TOKEN }).to_string()));
    }
    if let Some(namespace) = path
        .strip_prefix("/v2/namespaces/")
        .and_then(|rest| rest.strip_suffix("/repositories"))
    {
        return Some(hub_page(&state, namespace, param("page")));
    }
    if path == "/v2/_catalog" && fault == Some(Fault::Unreachable) {
        return None;
    }
    let admitted = match state.auth {
        Auth::Anonymous => true,
        Auth::Basic => authorization == basic,
        Auth::Bearer => authorization == format!("Bearer {TOKEN}"),
    };
    if !admitted {
        let challenge = match state.auth {
            Auth::Bearer => format!(r#"Bearer realm="http://{addr}/token",service="stub""#),
            _ => r#"Basic realm="stub""#.to_owned(),
        };
        let mut refused = reply("401 Unauthorized", errors("UNAUTHORIZED"));
        refused.headers.push(("WWW-Authenticate", challenge));
        return Some(refused);
    }
    if path == "/v2/_catalog" && fault == Some(Fault::Echo) {
        // The password crosses the 500-byte cut of a failure message, as a long error page would.
        let echo = format!("{} {} {authorization}", "e".repeat(440), state.password);
        return Some(reply("500 Internal Server Error", echo));
    }
    if path == "/v2/" {
        return Some(reply("200 OK", "{}".to_owned()));
    }
    if path == "/v2/_catalog" {
        let Some(catalog) = &state.catalog else {
            return Some(reply("404 Not Found", "404 page not found".to_owned()));
        };
        let n: usize = param("n").and_then(|n| n.parse().ok()).unwrap_or(100);
        let last = param("last").unwrap_or_default();
        let after: Vec<&String> = catalog.iter().filter(|name| **name > last).collect();
        let page: Vec<&String> = after.iter().copied().take(n).collect();
        let mut answer = reply("200 OK", json!({ "repositories": page }).to_string());
        if after.len() > n
            && let Some(last) = page.last()
        {
            let link = format!(r#"</v2/_catalog?last={last}&n={n}>; rel="next""#);
            answer.headers.push(("Link", link));
        }
        state.served_pages += 1;
        return Some(answer);
    }
    let rest = path.trim_start_matches("/v2/");
    if !matches!(method, "GET" | "HEAD") {
        let push = registry_push::Push {
            method,
            rest,
            digest: param("digest"),
            content_type: &written.content_type,
            body: written.body,
        };
        let State {
            uploads,
            images,
            tags,
            ..
        } = &mut *state;
        return Some(registry_push::answer(push, uploads, images, tags));
    }
    if state.broken.is_some_and(|broken| broken(rest)) {
        return Some(reply("500 Internal Server Error", errors("UNKNOWN")));
    }
    if let Some(repository) = rest.strip_suffix("/tags/list") {
        let Some(tags) = state.tags.get(repository) else {
            // GHCR answers 401, not 404, for a name the caller cannot see.
            if repository.ends_with("/refused") {
                return Some(reply("401 Unauthorized", errors("UNAUTHORIZED")));
            }
            return Some(reply("404 Not Found", errors("NAME_UNKNOWN")));
        };
        let names: Vec<&String> = tags.iter().map(|(tag, _)| tag).collect();
        return Some(reply(
            "200 OK",
            json!({ "name": repository, "tags": names }).to_string(),
        ));
    }
    if let Some(answer) = state.images.answer(rest, &state.tags) {
        return Some(answer);
    }
    Some(reply("404 Not Found", String::new()))
}

/// The Docker Hub listing: every repository of the namespace, one per page.
fn hub_page(state: &State, namespace: &str, page: Option<String>) -> Reply {
    let prefix = format!("{namespace}/");
    let names: Vec<&str> = state
        .tags
        .keys()
        .filter_map(|name| name.strip_prefix(&prefix))
        .collect();
    let page: usize = page.and_then(|page| page.parse().ok()).unwrap_or(1);
    let results: Vec<_> = names
        .get(page - 1)
        .map(|name| json!({ "name": name }))
        .into_iter()
        .collect();
    let next = (page < names.len())
        .then(|| format!("/v2/namespaces/{namespace}/repositories?page={}", page + 1));
    reply(
        "200 OK",
        json!({ "count": names.len(), "results": results, "next": next }).to_string(),
    )
}

pub(super) fn errors(code: &str) -> String {
    json!({ "errors": [{ "code": code, "message": code }] }).to_string()
}
