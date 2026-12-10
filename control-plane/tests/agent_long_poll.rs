//! Story 3.4 HTTPS long-poll fallback (`test-db` step, served binary; AC 1): a session of HTTP/1.1
//! `POST`s on the agent port stores the same reports as the gRPC stream; a delta or heartbeat without
//! a live session of its own cluster is refused, so the agent relists.

use std::sync::Arc;

use crate::blackbox::{
    TestResult,
    agent_stream::WITHIN,
    clusters::Plane,
    running::{
        delta, deployment_pod, digest_of, eventually, expected_lines as lines, heartbeat, snapshot,
    },
};
use rustls::pki_types::ServerName;
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// The open and the ended rows of one pod UID.
async fn rows_of(sql: &mut PgConnection, pod_uid: &str) -> TestResult<(i64, i64)> {
    let counted = |ended: bool| {
        query_scalar(
            "SELECT count(*) FROM agentgw.containers WHERE pod_uid = $1 AND (ended_at IS NOT NULL) = $2",
        )
        .bind(pod_uid)
        .bind(ended)
    };
    let open = counted(false).fetch_one(&mut *sql).await?;
    let ended = counted(true).fetch_one(&mut *sql).await?;
    Ok((open, ended))
}

#[sqlx::test(migrations = false)]
async fn a_long_poll_session_stores_snapshot_deltas_and_heartbeats(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "long-poll", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let quiet = plane.enrolled("quiet").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;

    // A snapshot without a session opens one; its 200 means that the rows are stored.
    let opened = poller
        .send(
            "",
            &snapshot(&[
                deployment_pod("web", "registry.example/web:1", "web-1"),
                deployment_pod("report", "registry.example/report:1", "report"),
            ]),
        )
        .await?;
    let session = opened
        .session()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;
    assert!(
        uuid::Uuid::parse_str(&session).is_ok(),
        "the session is a UUID: {session}"
    );
    assert_eq!(plane.pods(&agent)?, ["report", "web"]);
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);

    // A delta in the session: one pod changed, one gone, one new.
    let change = delta(
        &[
            deployment_pod("web", "registry.example/web:2", "web-2"),
            deployment_pod("cache", "registry.example/cache:1", "cache"),
        ],
        &["report"],
    );
    let stored = poller.send(&session, &change).await?;
    assert_eq!(stored.session()?, session, "the session stays");
    let (web, cache) = (digest_of("web-2"), digest_of("cache"));
    let expected = lines(&[
        (
            "shop/web/app",
            "Deployment/web",
            "registry.example/web:2",
            Some(&web),
        ),
        (
            "shop/cache/app",
            "Deployment/cache",
            "registry.example/cache:1",
            Some(&cache),
        ),
    ]);
    let running = plane.server.running(&plane.admin, &agent.id, None)?;
    assert_eq!(running.lines(), expected);

    // No resend rule: the same delta stored twice changes nothing.
    let again = poller.send(&session, &change).await?;
    assert_eq!(again.session()?, session);
    let mut sql = plane.store.sql().await?;
    assert_eq!(rows_of(&mut sql, "web").await?, (1, 1), "one open web row");
    assert_eq!(rows_of(&mut sql, "report").await?, (0, 1));
    assert_eq!(rows_of(&mut sql, "cache").await?, (1, 0));

    // A heartbeat in the session records its time. It comes on a new connection, as a quiet agent's
    // does (its idle connection closes before the next heartbeat): a session is not a connection.
    let reconnected = plane.port.poller(&agent.trust, agent.identity())?;
    let beat = reconnected.send(&session, &heartbeat()).await?;
    assert_eq!(beat.session()?, session);
    let first = plane.last_heartbeat(&agent)?;
    let first: jiff::Timestamp = first.as_str().ok_or("a heartbeat time")?.parse()?;
    let later = eventually("a later heartbeat", async || {
        poller.send(&session, &heartbeat()).await?.session()?;
        let beat = plane.last_heartbeat(&agent)?;
        let beat: Option<jiff::Timestamp> = beat.as_str().map(str::parse).transpose()?;
        Ok(beat.filter(|beat| *beat > first))
    })
    .await?;
    assert!(later > first);

    // The cluster comes from the certificate only: the other cluster has no row and no heartbeat.
    assert_eq!(plane.pods(&quiet)?, Vec::<String>::new());
    assert_eq!(plane.last_heartbeat(&quiet)?, Value::Null);
    let running = plane.server.running(&plane.admin, &agent.id, None)?;
    assert_eq!(running.lines(), expected, "heartbeats change no row");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_delta_without_a_live_session_is_412(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "no-session", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let other = plane.enrolled("prod-us-east").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let change = delta(
        &[deployment_pod("web", "registry.example/web:2", "web-2")],
        &[],
    );

    // The control: a session of this cluster serves, so a 412 below is the session rule.
    let opened = poller
        .send(
            "",
            &snapshot(&[deployment_pod("web", "registry.example/web:1", "web-1")]),
        )
        .await?;
    let session = opened
        .session()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;

    // A session that no cluster has, and no session: only a snapshot opens one.
    let unknown = uuid::Uuid::now_v7().to_string();
    for session in [unknown.as_str(), ""] {
        for (what, report) in [("a delta", &change), ("a heartbeat", &heartbeat())] {
            let answer = poller.send(session, report).await?;
            assert!(
                answer.is_status(412),
                "{what} in the session {session:?}: {answer:?}"
            );
        }
    }

    // A session ID belongs to its cluster: another cluster's certificate cannot use it.
    let intruder = plane.port.poller(&other.trust, other.identity())?;
    for (what, report) in [("a delta", &change), ("a heartbeat", &heartbeat())] {
        let answer = intruder.send(&session, report).await?;
        // 412, as for an unknown session: the answer does not show that the session exists.
        assert!(
            answer.is_status(412),
            "{what} in another cluster's session: {answer:?}"
        );
    }
    assert_eq!(plane.pods(&other)?, Vec::<String>::new());
    assert_eq!(plane.last_heartbeat(&other)?, Value::Null);
    let web = digest_of("web-1");
    let unchanged = lines(&[(
        "shop/web/app",
        "Deployment/web",
        "registry.example/web:1",
        Some(&web),
    )]);
    let running = plane.server.running(&plane.admin, &agent.id, None)?;
    assert_eq!(running.lines(), unchanged, "no refused delta is stored");
    assert_eq!(running.last_heartbeat_at, Value::Null);
    // The intruder did not end the session of its owner.
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );

    // A restart forgets every session: the agent gets 412, relists and opens a new one.
    let plane = plane.restart(|_| {})?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let answer = poller.send(&session, &change).await?;
    assert!(answer.is_status(412), "after a restart: {answer:?}");
    let running = plane.server.running(&plane.admin, &agent.id, None)?;
    assert_eq!(
        running.lines(),
        unchanged,
        "the rows stay through the restart"
    );
    let reopened = poller
        .send(
            "",
            &snapshot(&[deployment_pod("web", "registry.example/web:3", "web-3")]),
        )
        .await?
        .session()?;
    assert_ne!(reopened, session, "a new session");
    assert_eq!(poller.send(&reopened, &change).await?.session()?, reopened);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_long_poll_session_silent_for_90_s_is_no_longer_live(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "silent-session", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let first = snapshot(&[deployment_pod("web", "registry.example/web:1", "web-1")]);
    let session = poller.send("", &first).await?.session()?;
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );
    let beat = plane.last_heartbeat(&agent)?;

    // NOTE: a fixed wait: the limit under test is 90 s of silence (three missed heartbeats), and
    // any request before it would keep the session live.
    tokio::time::sleep(std::time::Duration::from_secs(95)).await;
    let late = poller.send(&session, &heartbeat()).await?;
    assert!(late.is_status(412), "{late:?}");
    assert_eq!(
        plane.last_heartbeat(&agent)?,
        beat,
        "the late heartbeat is not stored"
    );
    assert_ne!(poller.send("", &first).await?.session()?, session);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_long_poll_connection_offers_http_1_1_only(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "http1", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;

    // The port serves a client that offers no `h2`, as behind a proxy that blocks HTTP/2.
    let mut config = plane.port.strict(&agent.trust, agent.identity())?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tcp = TcpStream::connect(plane.port.addr).await?;
    let name = ServerName::try_from(agent.trust.server_name.clone())?;
    let connector = TlsConnector::from(Arc::new(config));
    let tls = tokio::time::timeout(WITHIN, connector.connect(name, tcp)).await??;
    assert_eq!(tls.get_ref().1.alpn_protocol(), Some(&b"http/1.1"[..]));
    drop(tls);

    // A whole session over that protocol; `session()` accepts only an HTTP/1.1 answer.
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let first = snapshot(&[deployment_pod("web", "registry.example/web:1", "web-1")]);
    let session = poller
        .send("", &first)
        .await?
        .session()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );
    assert_eq!(plane.pods(&agent)?, ["web"]);
    Ok(())
}
