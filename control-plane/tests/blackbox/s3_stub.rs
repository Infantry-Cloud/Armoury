//! A local stub of the S3 bucket calls (exists, create) and object calls (HEAD, PUT, GET), so the
//! tests need no object store.
//!
//! It is a test double, not an oracle: the assertions stay in the test files.

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use super::BUCKET;

#[derive(Default)]
struct State {
    bucket_exists: bool,
    requests: Vec<String>,
    /// Stored objects by key (the path after the bucket).
    objects: BTreeMap<String, Vec<u8>>,
    /// When set, every object key exists with these bytes and a PUT stores nothing.
    every_object: Option<Vec<u8>>,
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

    /// Makes every object key exist with `bytes`, as a store that holds other content would.
    pub fn answer_every_object_with(&self, bytes: &[u8]) {
        lock(&self.state).every_object = Some(bytes.to_vec());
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
                let key = path.strip_prefix(&prefix)?;
                (!key.is_empty()).then(|| (method.to_owned(), key.to_owned()))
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

    let (mut length, mut chunked) = (0_usize, false);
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

    let path = target.split('?').next().unwrap_or_default();
    let on_bucket = path.trim_matches('/') == BUCKET;
    let key = path
        .strip_prefix(&format!("/{BUCKET}/"))
        .filter(|key| !key.is_empty());
    let (status, body) = {
        let mut state = lock(state);
        state.requests.push(request_line.trim().to_owned());
        match (method.as_str(), on_bucket, key) {
            ("PUT", true, _) => {
                state.bucket_exists = true;
                ("200 OK", Vec::new())
            }
            ("HEAD" | "GET", true, _) if state.bucket_exists => ("200 OK", list_bucket()),
            ("HEAD" | "GET", true, _) => ("404 Not Found", no_such_bucket()),
            ("GET", false, None) if path == "/" => ("200 OK", list_buckets(state.bucket_exists)),
            ("PUT", false, Some(key)) if state.bucket_exists => {
                if state.every_object.is_none() {
                    state.objects.insert(key.to_owned(), sent);
                }
                ("200 OK", Vec::new())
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

fn list_bucket() -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Name>{BUCKET}</Name><Prefix></Prefix><KeyCount>0</KeyCount><MaxKeys>1000</MaxKeys><IsTruncated>false</IsTruncated></ListBucketResult>"#
    )
    .into_bytes()
}

fn list_buckets(bucket_exists: bool) -> Vec<u8> {
    let bucket = if bucket_exists {
        format!(
            "<Bucket><Name>{BUCKET}</Name><CreationDate>2026-01-01T00:00:00.000Z</CreationDate></Bucket>"
        )
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Owner><ID>stub</ID></Owner><Buckets>{bucket}</Buckets></ListAllMyBucketsResult>"#
    )
    .into_bytes()
}

fn no_such_bucket() -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Error><Code>NoSuchBucket</Code><Message>The specified bucket does not exist</Message><BucketName>{BUCKET}</BucketName><RequestId>stub</RequestId></Error>"#
    )
    .into_bytes()
}

fn no_such_key() -> Vec<u8> {
    br#"<?xml version="1.0" encoding="UTF-8"?><Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message><RequestId>stub</RequestId></Error>"#.to_vec()
}
