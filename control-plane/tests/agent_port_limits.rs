//! Story 3.3 agent port limits (`test-db` step, served binary; AC 2, DW-122): a newer report stream of
//! a cluster ends the older one, and silent or slow clients end at their time limits; at SIGTERM an
//! unfinished request holds the exit for at most the drain limit (DW-118). Story 3.4: a long-poll
//! report ends at its 90 s deadline, and one without a certificate is refused before its body.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use crate::blackbox::{
    TestResult,
    agent_identity::AgentKey,
    agent_poll::REPORTS,
    agent_port::{ENROLL, Trust},
    clusters::Plane,
    running::{container, digest_of, eventually, heartbeat, pod, snapshot},
};
use rustls::pki_types::ServerName;
use serde_json::Value;
use sqlx::PgPool;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::{TlsConnector, client::TlsStream};

const DEADLINE_EXCEEDED: u32 = 4;
const ABORTED: u32 = 10;
/// The limits under test, and the slack a loaded runner needs around them.
const HANDSHAKE: Duration = Duration::from_secs(10);
const FIRST_REQUEST: Duration = Duration::from_secs(30);
const SILENCE: Duration = Duration::from_secs(90);
const SLACK: Duration = Duration::from_secs(15);
const DRAIN: Duration = Duration::from_secs(10);

fn one_pod(name: &str) -> Value {
    let digest = digest_of(name);
    snapshot(&[pod(
        &format!("uid-{name}"),
        "default",
        name,
        ("Pod", name),
        &[container(
            "main",
            &format!("registry.example/{name}:1"),
            Some(&digest),
        )],
    )])
}

/// How long the server takes to end the connection: the time until a read gives no more bytes.
async fn closes_after(
    mut read: impl AsyncReadExt + Unpin,
    limit: Duration,
) -> TestResult<Duration> {
    let started = Instant::now();
    let mut buffer = [0_u8; 1024];
    loop {
        match tokio::time::timeout(limit, read.read(&mut buffer)).await {
            Ok(Ok(0) | Err(_)) => return Ok(started.elapsed()),
            Ok(Ok(_)) => {}
            Err(_) => return Err(format!("the connection is still open after {limit:?}").into()),
        }
    }
}

/// A TLS connection to the agent port offering `alpn`, with `identity` if any; it sends nothing yet.
async fn tls(
    plane: &Plane,
    trust: &Trust,
    identity: Option<(&[u8], &AgentKey)>,
    alpn: &[u8],
) -> TestResult<TlsStream<TcpStream>> {
    let mut config = plane.port.strict(trust, identity)?;
    config.alpn_protocols = vec![alpn.to_vec()];
    let tcp = TcpStream::connect(plane.port.addr).await?;
    let name = ServerName::try_from(trust.server_name.clone())?;
    Ok(TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await?)
}

fn within(elapsed: Duration, limit: Duration, what: &str) {
    assert!(
        limit - Duration::from_secs(2) <= elapsed && elapsed <= limit + SLACK,
        "{what}: ended after {elapsed:?}, the limit is {limit:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn a_newer_stream_of_a_cluster_ends_the_older(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "newer", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let older = plane.port.open_reports(&agent.trust, agent.identity())?;
    older.send(&one_pod("first")).await?;
    eventually("the older stream's snapshot", async || {
        let rows = plane.server.running(&plane.admin, &agent.id, None)?.rows;
        Ok((rows.len() == 1).then_some(()))
    })
    .await?;

    let newer = plane.port.open_reports(&agent.trust, agent.identity())?;
    newer.send(&one_pod("second")).await?;
    eventually("the newer stream's snapshot", async || {
        let rows = plane.server.running(&plane.admin, &agent.id, None)?.rows;
        Ok((rows.len() == 1 && rows[0]["pod"] == "second").then_some(()))
    })
    .await?;

    // The older stream's next message ends it; it stores nothing more.
    older.send(&one_pod("stale")).await?;
    let ended = older.ended().await?;
    assert!(ended.is_status(ABORTED), "{ended:?}");
    newer.send(&heartbeat()).await?;
    let ended = newer.finish().await?;
    assert!(ended.is_ok(), "the newer stream serves on: {ended:?}");
    let rows = plane.server.running(&plane.admin, &agent.id, None)?.rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0]["pod"], "second",
        "the older stream's last snapshot is not stored"
    );
    Ok(())
}

/// The value of `id` in the server's first HTTP/2 SETTINGS frame on `connection`.
async fn server_setting(mut connection: TlsStream<TcpStream>, id: u16) -> TestResult<Option<u32>> {
    // The client preface, then an empty SETTINGS frame (length 0, type 4, no flags, stream 0).
    connection
        .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\0\0\0\x04\0\0\0\0\0")
        .await?;
    let mut header = [0_u8; 9];
    tokio::time::timeout(SLACK, connection.read_exact(&mut header)).await??;
    assert_eq!(header[3], 4, "the server's first frame is SETTINGS");
    let length =
        usize::from(header[0]) << 16 | usize::from(header[1]) << 8 | usize::from(header[2]);
    let mut payload = vec![0_u8; length];
    tokio::time::timeout(SLACK, connection.read_exact(&mut payload)).await??;
    Ok(payload.as_chunks::<6>().0.iter().find_map(|entry| {
        (u16::from_be_bytes([entry[0], entry[1]]) == id)
            .then(|| u32::from_be_bytes([entry[2], entry[3], entry[4], entry[5]]))
    }))
}

#[sqlx::test(migrations = false)]
async fn a_report_connection_allows_8_concurrent_streams(superuser: PgPool) -> TestResult {
    const MAX_CONCURRENT_STREAMS: u16 = 3;
    let plane = Plane::start(&superuser, "streams", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let connection = tls(&plane, &agent.trust, agent.identity(), b"h2").await?;
    assert_eq!(
        server_setting(connection, MAX_CONCURRENT_STREAMS).await?,
        Some(8),
        "one valid key cannot hold hyper's default of 200 streams"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_silent_client_is_dropped_at_the_handshake_limit(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "handshake", &[]).await?;
    let silent = TcpStream::connect(plane.port.addr).await?;
    let elapsed = closes_after(silent, HANDSHAKE + SLACK).await?;
    within(elapsed, HANDSHAKE, "a client that sends no handshake");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_connection_without_a_request_is_dropped(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "no-request", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    // An agent's connection (certificate, `h2`) and an enrol connection (none, `http/1.1`) at once.
    let report_side = tls(&plane, &agent.trust, agent.identity(), b"h2").await?;
    let enrol_side = tls(&plane, &agent.trust, None, b"http/1.1").await?;
    let limit = FIRST_REQUEST + SLACK;
    let (report_side, enrol_side) = tokio::join!(
        closes_after(report_side, limit),
        closes_after(enrol_side, limit)
    );
    within(
        report_side?,
        FIRST_REQUEST,
        "an agent connection without a request",
    );
    within(
        enrol_side?,
        FIRST_REQUEST,
        "a connection without a certificate or a request",
    );
    Ok(())
}

type Trickled = (
    tokio::io::ReadHalf<TlsStream<TcpStream>>,
    tokio::task::JoinHandle<()>,
);

/// An enrolment whose body arrives one byte a second, so it never completes by itself in 30 s.
async fn trickled_enrolment(plane: &Plane) -> TestResult<Trickled> {
    let created = plane.server.create_cluster(&plane.admin, "prod-eu-west")?;
    let trust = plane.port.trust(&created.token.ca_fingerprint).await?;
    trickled(plane, &trust, None, ENROLL, 1000).await
}

/// A `POST` to `path` that announces `length` bytes and sends one a second.
async fn trickled(
    plane: &Plane,
    trust: &Trust,
    identity: Option<(&[u8], &AgentKey)>,
    path: &str,
    length: usize,
) -> TestResult<Trickled> {
    let connection = tls(plane, trust, identity, b"http/1.1").await?;
    let (read, mut write) = tokio::io::split(connection);
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-protobuf\r\nContent-Length: {length}\r\n\r\n",
        trust.server_name
    );
    write.write_all(head.as_bytes()).await?;
    let trickle = tokio::spawn(async move {
        for _ in 0..length.min(1000) {
            if write.write_all(b"x").await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    Ok((read, trickle))
}

#[sqlx::test(migrations = false)]
async fn a_trickled_enrolment_ends_at_its_deadline(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "trickle", &[]).await?;
    let (mut read, trickle) = trickled_enrolment(&plane).await?;
    let started = Instant::now();
    let mut answer = Vec::new();
    let read = tokio::time::timeout(FIRST_REQUEST + SLACK, read.read_to_end(&mut answer)).await;
    trickle.abort();
    let elapsed = started.elapsed();
    let answer = String::from_utf8_lossy(&answer);
    assert!(
        read.is_ok(),
        "the enrolment is still open after {elapsed:?}: {answer}"
    );
    within(elapsed, FIRST_REQUEST, "a trickled enrolment");
    assert!(answer.starts_with("HTTP/1.1 408"), "{answer}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn sigterm_closes_an_unfinished_request_at_the_drain_limit(superuser: PgPool) -> TestResult {
    let mut plane = Plane::start(&superuser, "drain", &[]).await?;
    let (_read, trickle) = trickled_enrolment(&plane).await?;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let started = Instant::now();
    plane.server.terminate()?;
    // Without the drain limit the request holds the exit until its own 30 s deadline.
    let exited = plane.server.exits_within(DRAIN + SLACK / 3)?;
    trickle.abort();
    assert!(
        exited,
        "the control plane exits at the drain limit, not after {:?}:\n{}",
        started.elapsed(),
        plane.server.log()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_silent_report_stream_ends_after_90_s(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "silent-stream", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&one_pod("quiet")).await?;
    let started = Instant::now();
    let ended = stream.ended_within(SILENCE + SLACK).await?;
    assert!(ended.is_status(DEADLINE_EXCEEDED), "{ended:?}");
    within(started.elapsed(), SILENCE, "a silent report stream");
    Ok(())
}

/// The answer on `read` within `limit`, and how long it took.
async fn answer_within(
    mut read: impl AsyncReadExt + Unpin,
    limit: Duration,
) -> TestResult<(String, Duration)> {
    let (started, mut answer) = (Instant::now(), Vec::new());
    let read = tokio::time::timeout(limit, read.read_to_end(&mut answer)).await;
    let answer = String::from_utf8_lossy(&answer).into_owned();
    read.map_err(|_| format!("no end within {limit:?}: {answer}"))??;
    Ok((answer, started.elapsed()))
}

#[sqlx::test(migrations = false)]
async fn a_trickled_long_poll_report_ends_at_its_deadline(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "poll-trickle", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let (read, trickle) = trickled(&plane, &agent.trust, agent.identity(), REPORTS, 1000).await?;
    let ended = answer_within(read, SILENCE + SLACK).await;
    trickle.abort();
    let (answer, elapsed) = ended?;
    within(elapsed, SILENCE, "a trickled long-poll report");
    assert!(answer.starts_with("HTTP/1.1 408"), "{answer}");
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_long_poll_report_without_a_certificate_is_refused_before_its_body(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-anonymous", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    // 16 MiB announced: the port answers at once instead of buffering the body for 90 s.
    let (read, trickle) = trickled(&plane, &agent.trust, None, REPORTS, 16 << 20).await?;
    let ended = answer_within(read, SLACK).await;
    trickle.abort();
    let (answer, _) = ended?;
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    Ok(())
}
