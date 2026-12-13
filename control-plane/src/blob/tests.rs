//! Object store tests against a loopback stub that answers each request with the next status.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex},
};

use super::*;

/// One request as the store sent it.
#[derive(Debug)]
pub(super) struct Seen {
    pub(super) line: String,
    host: String,
    body: String,
}

/// Answers each request on a loopback port with the next of `statuses` and no body, recording it.
pub(super) fn listen(statuses: Vec<u16>) -> (SocketAddr, Arc<Mutex<Vec<Seen>>>) {
    listen_with(statuses.into_iter().map(|status| (status, "")).collect())
}

/// As `listen`, each answer with its status and body.
pub(super) fn listen_with(
    answers: Vec<(u16, &'static str)>,
) -> (SocketAddr, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("address");
    (addr, answer(listener, answers))
}

/// A loopback address that accepts no connection: bound once, then released.
fn closed_address() -> SocketAddr {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .expect("bind")
        .local_addr()
        .expect("address")
}

fn answer(listener: TcpListener, answers: Vec<(u16, &'static str)>) -> Arc<Mutex<Vec<Seen>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::clone(&seen);
    std::thread::spawn(move || {
        let mut answers = answers.into_iter();
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let (mut host, mut length) = (String::new(), 0);
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).expect("header");
                    let Some((name, value)) = header.trim_end().split_once(':') else {
                        break;
                    };
                    match name.to_ascii_lowercase().as_str() {
                        "host" => value.trim().clone_into(&mut host),
                        "content-length" => length = value.trim().parse().expect("length"),
                        _ => {}
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).expect("body");
                shared.lock().expect("lock").push(Seen {
                    line: line.trim_end().to_owned(),
                    host,
                    body: String::from_utf8(body).expect("utf-8 body"),
                });
                let (status, body) = answers.next().unwrap_or((500, ""));
                write!(
                    stream,
                    "HTTP/1.1 {status} Stub\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
                .expect("answer");
                line.clear();
            }
        }
    });
    seen
}

pub(super) fn store(endpoint: String, region: &str, path_style: bool) -> Store {
    // Per-run keys: the stub checks no signature.
    let run = std::process::id().to_string();
    Store::new(Config {
        endpoint,
        bucket: "armoury".to_owned(),
        region: region.to_owned(),
        path_style,
        access_key_id: format!("key-{run}"),
        secret_access_key: format!("secret-{run}"),
    })
    .expect("store")
}

#[tokio::test]
async fn creates_the_bucket_with_its_region_outside_us_east_1() {
    let (addr, seen) = listen(vec![404, 200]);
    let store = store(format!("http://{addr}"), "eu-west-1", true);
    assert!(store.ensure_bucket().await.expect("ensure bucket"));
    let seen = seen.lock().expect("lock");
    assert!(seen[1].line.starts_with("PUT /armoury"), "{seen:?}");
    assert!(
        seen[1]
            .body
            .contains("<LocationConstraint>eu-west-1</LocationConstraint>"),
        "{seen:?}"
    );
}

#[tokio::test]
async fn virtual_host_style_puts_the_bucket_in_the_host_name() {
    let (addr, seen) = listen(vec![200]);
    let mut store = store(
        format!("http://localhost:{}", addr.port()),
        DEFAULT_REGION,
        false,
    );
    store.http = reqwest::Client::builder()
        .resolve("armoury.localhost", addr)
        .build()
        .expect("client");
    assert!(store.bucket_exists().await.expect("bucket check"));
    let seen = seen.lock().expect("lock");
    assert_eq!(seen[0].host, format!("armoury.localhost:{}", addr.port()));
    assert!(!seen[0].line.contains("/armoury"), "{seen:?}");
}

#[tokio::test]
async fn retries_the_bucket_step_until_the_store_answers() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("address");
    // A store that is still starting: the first connection closes without an answer.
    let starting = std::thread::spawn(move || {
        drop(listener.accept().expect("first connection"));
        answer(listener, vec![(200, "")])
    });
    let store = store(format!("http://{addr}"), DEFAULT_REGION, true);
    let started = Instant::now();
    let created = store
        .ensure_bucket_until(started + Duration::from_secs(20))
        .await
        .expect("the store answers before the deadline");
    assert!(!created, "the bucket exists");
    assert!(
        started.elapsed() >= RETRY_DELAY,
        "the bucket step waited before its second attempt"
    );
    let seen = starting.join().expect("store");
    let seen = seen.lock().expect("lock");
    assert_eq!(
        seen.len(),
        1,
        "one answered request after the dropped one: {seen:?}"
    );
    assert!(seen[0].line.starts_with("HEAD /armoury"), "{seen:?}");
}

#[tokio::test]
async fn retries_the_bucket_step_while_the_store_answers_5xx() {
    // HEAD 503, HEAD 500, then HEAD 404 and the PUT that creates the bucket.
    let (addr, seen) = listen(vec![503, 500, 404, 200]);
    let recovering = store(format!("http://{addr}"), DEFAULT_REGION, true);
    let created = recovering
        .ensure_bucket_until(Instant::now() + Duration::from_secs(20))
        .await
        .expect("the store recovers before the deadline");
    assert!(created, "the bucket was created");
    assert_eq!(seen.lock().expect("lock").len(), 4);

    // A 4xx is not transient: it fails at once.
    let (addr, seen) = listen(vec![403]);
    let refusing = store(format!("http://{addr}"), DEFAULT_REGION, true);
    let error = refusing
        .ensure_bucket_until(Instant::now() + Duration::from_secs(20))
        .await
        .expect_err("403 is final");
    assert!(matches!(error, Error::Status { .. }), "{error}");
    assert_eq!(seen.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn gives_up_on_a_silent_store_at_the_deadline() {
    let store = store(format!("http://{}", closed_address()), DEFAULT_REGION, true);
    let started = Instant::now();
    let error = store
        .ensure_bucket_until(started + Duration::from_secs(2))
        .await
        .expect_err("nothing answers");
    assert!(matches!(error, Error::Unreachable { .. }), "{error}");
    assert!(
        started.elapsed() >= Duration::from_secs(2),
        "it retried until the deadline"
    );
}

#[tokio::test]
async fn maps_404_to_missing_and_403_to_an_error() {
    let (addr, _seen) = listen(vec![404, 403]);
    let store = store(format!("http://{addr}"), DEFAULT_REGION, true);
    assert!(!store.bucket_exists().await.expect("404 is an answer"));
    let error = store.bucket_exists().await.expect_err("403 is an error");
    assert!(
        matches!(error, Error::Status { status, .. } if status == reqwest::StatusCode::FORBIDDEN),
        "{error}"
    );
}
