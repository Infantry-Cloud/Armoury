//! Story 3.4 long-poll store refusals (`test-db` step, served binary; AC 1): a certificate refused
//! while its body is on the way stores nothing (403), and an earlier generation opens no session.

use std::time::Duration;

use crate::blackbox::{
    TestResult,
    agent_poll::{REPORTS, report_request},
    agent_port::Trust,
    agent_raw::{post_head, tls},
    clusters::Plane,
    running::{heartbeat, one_deployment as first},
};
use serde_json::Value;
use sqlx::PgPool;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const WITHIN: Duration = Duration::from_secs(15);

/// The next answer head on `stream`, read one byte at a time.
async fn answer_head(stream: &mut (impl AsyncRead + Unpin)) -> TestResult<String> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(tokio::time::timeout(WITHIN, stream.read_u8()).await??);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

/// Sends the head of a report of `length` bytes with `Expect: 100-continue` and reads the `100`:
/// the route passed `gate` and its handler waits for the body.
async fn continued(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    trust: &Trust,
    length: usize,
) -> TestResult {
    let head = post_head(trust, REPORTS, length);
    let head = head.replacen("\r\n\r\n", "\r\nExpect: 100-continue\r\n\r\n", 1);
    stream.write_all(head.as_bytes()).await?;
    let answer = answer_head(stream).await?;
    assert!(answer.starts_with("HTTP/1.1 100"), "{answer}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_certificate_revoked_while_its_body_arrives_stores_nothing(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-store-revoked", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let session = poller.send("", &first("web")).await?.session()?;
    let body = report_request(&session, &heartbeat())?;
    let mut open = tls(&plane, &agent.trust, agent.identity(), b"http/1.1").await?;
    continued(&mut open, &agent.trust, body.len()).await?;

    // Revoked after `gate` admitted the request: only the store's check under the row lock is left.
    let response = plane.server.revoke_cluster(&plane.admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    open.write_all(&body).await?;
    let answer = answer_head(&mut open).await?;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);
    assert_eq!(plane.pods(&agent)?, ["web"]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_earlier_generation_whose_snapshot_arrives_late_ends_no_live_session(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-store-generation", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let earlier = plane.enrolled("prod-us-east").await?;
    let body = report_request("", &first("stale"))?;
    let mut open = tls(&plane, &earlier.trust, earlier.identity(), b"http/1.1").await?;
    continued(&mut open, &earlier.trust, body.len()).await?;

    // A second enrolment and its session arrive while the earlier generation's snapshot is on the way.
    let current = plane.enrol(&server.new_token(admin, &earlier.id)?).await?;
    let renewed = plane.port.poller(&current.trust, current.identity())?;
    let live = renewed.send("", &first("api")).await?.session()?;
    open.write_all(&body).await?;
    let answer = answer_head(&mut open).await?;
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");

    // The refused snapshot opened no session, so the current one is still the newest.
    let next = renewed.send(&live, &heartbeat()).await?;
    assert_eq!(next.session()?, live, "the current session stays live");
    assert_eq!(plane.pods(&current)?, ["api"]);
    Ok(())
}
