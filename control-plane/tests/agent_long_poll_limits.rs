//! Story 3.4 long-poll limits (`test-db` step, served binary; AC 1): a report ends at its 90 s
//! deadline, and a caller without an admitted certificate is refused before its body is read.

use std::time::{Duration, Instant};

use crate::blackbox::{
    TestResult,
    agent_poll::REPORTS,
    agent_raw::{post_head, tls, trickled},
    clusters::Plane,
};
use serde_json::Value;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The request deadline under test, and the slack a loaded runner needs around it.
const DEADLINE: Duration = Duration::from_secs(90);
const SLACK: Duration = Duration::from_secs(15);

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
    let ended = answer_within(read, DEADLINE + SLACK).await;
    trickle.abort();
    let (answer, elapsed) = ended?;
    assert!(
        DEADLINE - Duration::from_secs(2) <= elapsed && elapsed <= DEADLINE + SLACK,
        "a trickled long-poll report ended after {elapsed:?}, the deadline is {DEADLINE:?}"
    );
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

#[sqlx::test(migrations = false)]
async fn a_certificate_revoked_on_an_open_connection_is_refused_before_its_body(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-revoked-body", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let mut open = tls(&plane, &agent.trust, agent.identity(), b"http/1.1").await?;
    // The control: the connection serves a request (an empty body is 400) and stays open.
    let empty = post_head(&agent.trust, REPORTS, 0);
    open.write_all(empty.as_bytes()).await?;
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        let byte = tokio::time::timeout(SLACK, open.read_u8()).await??;
        answer.push(byte);
    }
    let answer = String::from_utf8_lossy(&answer);
    assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");

    let response = plane.server.revoke_cluster(&plane.admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    // 16 MiB announced and no byte sent: the port answers at once instead of waiting for the body.
    let announced = post_head(&agent.trust, REPORTS, 16 << 20);
    open.write_all(announced.as_bytes()).await?;
    let (answer, _) = answer_within(open, SLACK).await?;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    Ok(())
}
