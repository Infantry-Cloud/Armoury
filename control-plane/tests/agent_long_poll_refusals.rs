//! Story 3.4 long-poll refusals (`test-db` step, served binary; AC 1): the long-poll route admits only
//! a current client certificate of the built-in CA, checks it again at each request, and stores
//! nothing from a malformed or oversized body.

use agent_proto::port::REPORT_LIMIT;

use crate::blackbox::{
    TestResult,
    agent_identity::foreign_identity,
    agent_poll::{Polled, report_request},
    clusters::Plane,
    running::{delta, deployment_pod, heartbeat, many_pods, one_deployment as first},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_scalar};

/// Every row of the running inventory, of every cluster.
async fn stored_rows(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM agentgw.containers")
        .fetch_one(sql)
        .await?)
}

#[sqlx::test(migrations = false)]
async fn a_long_poll_report_without_a_valid_client_certificate_is_refused(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-refusals", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let control = plane.enrolled("control").await?;
    let earlier = plane.enrolled("renewed").await?;
    let current = plane.enrol(&server.new_token(admin, &earlier.id)?).await?;
    let revoked = plane.enrolled("revoked").await?;
    let response = server.revoke_cluster(admin, &revoked.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    // Another CA's certificate that names the control cluster and its generation.
    let (_, generation) = control.certificate.cluster()?;
    let (foreign_der, foreign_key) =
        foreign_identity(&format!("urn:armoury:cluster:{}:{generation}", control.id))?;

    // The control: the route serves a valid certificate, so a refusal below is not a closed port.
    let poller = plane.port.poller(&control.trust, control.identity())?;
    let session = poller
        .send("", &first("control"))
        .await?
        .session()
        .map_err(|error| format!("{error}\n{}", server.log()))?;

    // Without a certificate the route itself answers: 401.
    let anonymous = plane.port.poller(&control.trust, None)?;
    for (what, session) in [("a new session", ""), ("the control's session", &session)] {
        let answer = anonymous.send(session, &first("intruder")).await?;
        assert!(answer.is_status(401), "no certificate, {what}: {answer:?}");
    }
    for (what, identity) in [
        (
            "a certificate of another CA",
            Some((foreign_der.as_slice(), &foreign_key)),
        ),
        ("a certificate of an earlier generation", earlier.identity()),
        ("the certificate of a revoked cluster", revoked.identity()),
    ] {
        let intruder = plane.port.poller(&control.trust, identity)?;
        for session in ["", &session] {
            let answer = intruder.send(session, &first("intruder")).await?;
            assert!(answer.is_refusal(), "{what}: {answer:?}");
        }
    }

    // No refused request wrote a row or ended the control's session.
    let mut sql = plane.store.sql().await?;
    assert_eq!(stored_rows(&mut sql).await?, 1, "the control row only");
    assert_eq!(plane.pods(&control)?, ["control"]);
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );
    // The current certificate of the renewed cluster reports.
    let renewed = plane.port.poller(&current.trust, current.identity())?;
    renewed.send("", &first("current")).await?.session()?;
    assert_eq!(plane.pods(&current)?, ["current"]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revoked_cluster_is_refused_over_long_poll(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "poll-revoked", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let change = delta(
        &[deployment_pod("late", "registry.example/late:1", "late")],
        &[],
    );

    // Revoked mid-session: the open connection gets 403 at its next request, and nothing is stored.
    let agent = plane.enrolled("prod-eu-west").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let session = poller
        .send("", &first("web"))
        .await?
        .session()
        .map_err(|error| format!("{error}\n{}", server.log()))?;
    let response = server.revoke_cluster(admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    for (what, report) in [("a delta", &change), ("a heartbeat", &heartbeat())] {
        let answer = poller.send(&session, report).await?;
        assert!(
            answer.is_status(403),
            "{what} after the revocation: {answer:?}"
        );
    }
    assert_eq!(
        plane.pods(&agent)?,
        ["web"],
        "the rows stay, without the delta"
    );
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);
    // A new connection with the revoked certificate opens no session.
    let again = plane.port.poller(&agent.trust, agent.identity())?;
    let answer = again.send("", &first("again")).await?;
    assert!(answer.is_refusal(), "{answer:?}");
    assert_eq!(plane.pods(&agent)?, ["web"]);

    // A second enrolment ends the earlier generation's session in the same way.
    let earlier = plane.enrolled("prod-us-east").await?;
    let poller = plane.port.poller(&earlier.trust, earlier.identity())?;
    let session = poller.send("", &first("api")).await?.session()?;
    let current = plane.enrol(&server.new_token(admin, &earlier.id)?).await?;
    let answer = poller.send(&session, &change).await?;
    assert!(answer.is_status(403), "an earlier generation: {answer:?}");
    assert_eq!(plane.pods(&earlier)?, ["api"]);
    let renewed = plane.port.poller(&current.trust, current.identity())?;
    let current_session = renewed.send("", &first("api-2")).await?.session()?;
    assert_eq!(plane.pods(&current)?, ["api-2"]);
    // A new session of the earlier generation, on its open connection, ends no live session.
    let stale = poller.send("", &first("stale")).await?;
    assert!(
        stale.is_status(403),
        "an earlier generation's new session: {stale:?}"
    );
    let next = renewed.send(&current_session, &heartbeat()).await?;
    assert_eq!(
        next.session()?,
        current_session,
        "the current session stays live"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_malformed_or_oversized_long_poll_request_writes_nothing(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "poll-invalid", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    // Each case gets a live session of its own, so its answer is about the body only.
    let opened = async || -> TestResult<String> {
        let answer = poller.send("", &first("kept")).await?;
        let session = answer.session();
        Ok(session.map_err(|error| format!("{error}\n{}", plane.server.log()))?)
    };
    opened().await?;

    // Bytes that are no `ReportRequest`: a field whose length runs past the message.
    let undecodable = poller
        .post(vec![0x0a, 0xff, 0xff, 0xff, 0x0f, 0x01])
        .await?;
    assert!(undecodable.is_status(400), "undecodable: {undecodable:?}");
    // A request without a report, and reports that the gRPC stream refuses as INVALID_ARGUMENT.
    let invalid = [
        ("no report kind", json!({})),
        (
            "a pod without a UID",
            delta(&[deployment_pod("", "registry.example/web:1", "bad")], &[]),
        ),
        ("NUL in a removed pod UID", delta(&[], &["kept", "uid\0"])),
    ];
    for (what, report) in &invalid {
        let session = opened().await?;
        let answer = poller.send(&session, report).await?;
        assert!(answer.is_status(400), "{what}: {answer:?}");
    }

    // One request above the 16 MiB limit: each pod is valid, only the size refuses it. The server may
    // answer 413 or end the connection before the body is sent; it never stores the pods.
    let session = opened().await?;
    let oversized = many_pods(4_300, |index| format!("uid-many-{index}"));
    let answer = poller.send(&session, &oversized).await?;
    assert!(
        answer.is_status(413) || matches!(answer, Polled::Closed(_)),
        "a request above 16 MiB: {answer:?}"
    );
    assert_eq!(
        plane.pods(&agent)?,
        ["kept"],
        "no refused request is stored"
    );
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);

    // A valid request just below the port's 16 MiB limit (about 15.5 MiB) is stored.
    // NOTE: one pod UID throughout keeps the write to one row, so the shared test database stays quick.
    let large = plane.port.poller(&agent.trust, agent.identity())?;
    let body = report_request("", &many_pods(3_900, |_| "uid-many".to_owned()))?;
    assert!(
        (15 << 20..REPORT_LIMIT).contains(&body.len()),
        "{} bytes",
        body.len()
    );
    let answer = large.post(body).await?;
    answer
        .session()
        .map_err(|error| format!("a request of 15.5 MiB: {error}"))?;
    assert_eq!(
        plane.pods(&agent)?,
        ["many-3899"],
        "the one row of 15.5 MiB"
    );
    Ok(())
}
