//! A local stub of the S3 bucket calls (exists, create, list) and object calls (HEAD, PUT, GET), so
//! the tests need no object store. A PUT with `If-None-Match: *` never replaces an object (412).
//!
//! It is a test double, not an oracle: the assertions stay in the test files.

mod answers;

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use percent_encoding::percent_decode_str;

use super::BUCKET;
use answers::{
    Page, internal_error, list_bucket, list_buckets, list_objects, no_such_bucket, no_such_key,
    precondition_failed,
};

/// One received call, as a refusal rule sees it.
pub struct Call<'a> {
    pub method: &'a str,
    /// The object key, or the prefix of a list call.
    pub key: &'a str,
    /// True for a `ListObjectsV2` call.
    pub list: bool,
}

type Refusal = Box<dyn Fn(&Call<'_>) -> bool + Send>;
type KeyRule = Box<dyn Fn(&str) -> bool + Send>;

#[derive(Default)]
struct State {
    bucket_exists: bool,
    requests: Vec<String>,
    /// Stored objects by key (the path after the bucket, decoded).
    objects: BTreeMap<String, Vec<u8>>,
    /// When set, every object key exists with these bytes and a PUT stores nothing.
    every_object: Option<Vec<u8>>,
    /// Every object PUT: its key, and true when it carried `If-None-Match: *`.
    writes: Vec<(String, bool)>,
    /// The object and list calls that get a 500 answer.
    refusal: Option<Refusal>,
    /// The new keys at which another writer is always first, and the bytes that it stores.
    taken: Option<(KeyRule, Vec<u8>)>,
}

/// Answers path-style requests for the bucket `armoury` on a loopback port.
pub struct S3Stub {
    addr: SocketAddr,
    state: Arc<Mutex<State>>,
}

impl S3Stub {
    /// Starts the stub; the thread ends with the test process.
    pub fn start(bucket_exists: bool) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(State {
            bucket_exists,
            ..State::default()
        }));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // A broken request must not stop the stub; the test sees the missing answer.
                let _ = answer(stream, &shared);
            }
        });
        Ok(Self { addr, state })
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn bucket_exists(&self) -> bool {
        lock(&self.state).bucket_exists
    }

    /// Makes the bucket exist or not, as an object store that lost or gained it would.
    pub fn set_bucket_exists(&self, exists: bool) {
        lock(&self.state).bucket_exists = exists;
    }

    /// Every request line so far, for failure messages.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// Every stored object as (key, bytes), ordered by key.
    pub fn objects(&self) -> Vec<(String, Vec<u8>)> {
        let state = lock(&self.state);
        state
            .objects
            .iter()
            .map(|(key, bytes)| (key.clone(), bytes.clone()))
            .collect()
    }

    /// Stores `bytes` under `key`, as another writer of the bucket would.
    pub fn put(&self, key: &str, bytes: &[u8]) {
        let mut state = lock(&self.state);
        state.objects.insert(key.to_owned(), bytes.to_vec());
    }

    /// Makes every object key exist with `bytes`, as a store that holds other content would.
    pub fn answer_every_object_with(&self, bytes: &[u8]) {
        lock(&self.state).every_object = Some(bytes.to_vec());
    }

    /// Every object PUT so far as (key, it carried `If-None-Match: *`), refused ones included.
    pub fn writes(&self) -> Vec<(String, bool)> {
        lock(&self.state).writes.clone()
    }

    /// Answers 500 to each object or list call that `rule` selects, until `refuse_nothing`.
    pub fn refuse_when(&self, rule: impl Fn(&Call<'_>) -> bool + Send + 'static) {
        lock(&self.state).refusal = Some(Box::new(rule));
    }

    pub fn refuse_nothing(&self) {
        lock(&self.state).refusal = None;
    }

    /// Stores `bytes` under each new key that `rule` selects before its PUT: another writer is first.
    pub fn take_new_keys(&self, rule: impl Fn(&str) -> bool + Send + 'static, bytes: &[u8]) {
        lock(&self.state).taken = Some((Box::new(rule), bytes.to_vec()));
    }

    /// The object calls so far as (method, key), in the order received.
    pub fn object_calls(&self) -> Vec<(String, String)> {
        let prefix = format!("/{BUCKET}/");
        self.requests()
            .iter()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let method = parts.next()?;
                let path = parts.next()?.split('?').next()?;
                let key = decoded(path.strip_prefix(&prefix)?);
                (!key.is_empty()).then(|| (method.to_owned(), key))
            })
            .collect()
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn answer(stream: TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut stream = stream;

    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();

    let (mut length, mut chunked, mut write_once) = (0_usize, false, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        let header = header.to_ascii_lowercase();
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        chunked |= header.starts_with("transfer-encoding:") && header.contains("chunked");
        write_once |= header.strip_prefix("if-none-match:").map(str::trim) == Some("*");
        if header.starts_with("expect:") && header.contains("100-continue") {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
    }
    let mut sent = Vec::new();
    if chunked {
        let mut line = String::new();
        while reader.read_line(&mut line)? != 0 && line.trim() != "0" {
            line.clear();
        }
    } else {
        reader.by_ref().take(length as u64).read_to_end(&mut sent)?;
    }

    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let on_bucket = path.trim_matches('/') == BUCKET;
    let key = path
        .strip_prefix(&format!("/{BUCKET}/"))
        .filter(|key| !key.is_empty())
        .map(decoded);
    let list =
        on_bucket && method == "GET" && parameter(query, "list-type").as_deref() == Some("2");
    let prefix = parameter(query, "prefix").unwrap_or_default();
    let (status, body) = {
        let mut state = lock(state);
        state.requests.push(request_line.trim().to_owned());
        let call = Call {
            method: &method,
            key: key.as_deref().unwrap_or(&prefix),
            list,
        };
        let refused =
            (list || key.is_some()) && state.refusal.as_ref().is_some_and(|refuses| refuses(&call));
        // `writes` documents refused PUTs too, so they are recorded before the answer.
        if let (true, Some(key)) = (method == "PUT" && state.bucket_exists, key.as_deref()) {
            state.writes.push((key.to_owned(), write_once));
        }
        match (method.as_str(), on_bucket, key.as_deref()) {
            _ if refused => ("500 Internal Server Error", internal_error()),
            ("PUT", true, _) => {
                state.bucket_exists = true;
                ("200 OK", Vec::new())
            }
            ("GET", true, _) if state.bucket_exists && list => {
                ("200 OK", listed(&state.objects, query, &prefix))
            }
            ("HEAD" | "GET", true, _) if state.bucket_exists => ("200 OK", list_bucket()),
            ("HEAD" | "GET", true, _) => ("404 Not Found", no_such_bucket()),
            ("GET", false, None) if path == "/" => ("200 OK", list_buckets(state.bucket_exists)),
            ("PUT", false, Some(key)) if state.bucket_exists => {
                store(&mut state, key, sent, write_once)
            }
            ("HEAD" | "GET", false, Some(key)) if state.bucket_exists => {
                match state.every_object.as_ref().or(state.objects.get(key)) {
                    Some(bytes) => ("200 OK", bytes.clone()),
                    None => ("404 Not Found", no_such_key()),
                }
            }
            _ => ("404 Not Found", no_such_bucket()),
        }
    };
    // A HEAD answer carries the length of the body that a GET would send.
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nx-amz-request-id: stub\r\nx-amz-bucket-region: us-east-1\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if method == "HEAD" {
        return Ok(());
    }
    stream.write_all(&body)
}

/// A PUT of `sent` under `key`: an object that exists stays when the PUT is `write_once`.
fn store(state: &mut State, key: &str, sent: Vec<u8>, write_once: bool) -> (&'static str, Vec<u8>) {
    if state.every_object.is_none() {
        let first = state
            .taken
            .as_ref()
            .filter(|(taken, _)| taken(key) && !state.objects.contains_key(key))
            .map(|(_, bytes)| bytes.clone());
        if let Some(bytes) = first {
            state.objects.insert(key.to_owned(), bytes);
        }
    }
    let exists = state.every_object.is_some() || state.objects.contains_key(key);
    if write_once && exists {
        return ("412 Precondition Failed", precondition_failed());
    }
    if state.every_object.is_none() {
        state.objects.insert(key.to_owned(), sent);
    }
    ("200 OK", Vec::new())
}

/// One `ListObjectsV2` page of `objects`: `prefix`, `start-after`, `continuation-token`, `max-keys`.
fn listed(objects: &BTreeMap<String, Vec<u8>>, query: &str, prefix: &str) -> Vec<u8> {
    let after = parameter(query, "continuation-token")
        .or_else(|| parameter(query, "start-after"))
        .unwrap_or_default();
    let max_keys = parameter(query, "max-keys")
        .and_then(|value| value.parse().ok())
        .unwrap_or(1000);
    let mut matching = objects
        .iter()
        .filter(|(key, _)| key.starts_with(prefix) && key.as_str() > after.as_str())
        .map(|(key, bytes)| (key.as_str(), bytes.len()));
    let keys: Vec<(&str, usize)> = matching.by_ref().take(max_keys).collect();
    let next = matching.next().and(keys.last()).map(|(key, _)| *key);
    list_objects(&Page {
        prefix,
        max_keys,
        keys,
        next,
        url_encoded: parameter(query, "encoding-type").as_deref() == Some("url"),
    })
}

/// The decoded value of the query parameter `name`.
fn parameter(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| decoded(value))
}

fn decoded(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}
