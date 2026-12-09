//! Story 3.2 refusal tests (`test-db` step, served binary, gRPC client; AC 2, AC 4): a report without a
//! valid client certificate writes nothing, a revocation ends the stream and keeps the rows, and a
//! malformed or oversized report or a bad page query writes or reads nothing.

use crate::blackbox::{
    TestResult,
    agent_identity::foreign_identity,
    agent_stream::frame,
    clusters::Plane,
    running::{container, digest_of, encode_report, eventually, heartbeat, pod, snapshot},
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};

const PERMISSION_DENIED: u32 = 7;
const UNAUTHENTICATED: u32 = 16;
/// What tonic 0.14.9 answers to bytes that are no `Report`, and to a message above the limit.
const MALFORMED: u32 = 13;
const OVERSIZED: u32 = 11;

async fn stored_rows(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM agentgw.containers")
        .fetch_one(sql)
        .await?)
}

/// A snapshot of `count` pods, each within the limits of a stored text: only their number sets its size.
/// `uid` names each pod's UID from its index; one UID for all stores one row (the last one wins).
fn many_pods(count: usize, uid: fn(usize) -> String) -> Value {
    let image = format!("registry.example/{}:1", "a".repeat(4_000));
    let containers = [container("main", &image, Some(&digest_of("many")))];
    let each = |index| {
        let name = format!("many-{index}");
        pod(&uid(index), "default", &name, ("Pod", "many"), &containers)
    };
    snapshot(&(0..count).map(each).collect::<Vec<Value>>())
}

/// A snapshot of one pod with one resolved container, unique to `name`.
fn one_pod(name: &str) -> Value {
    snapshot(&[pod(
        &format!("uid-{name}"),
        "default",
        name,
        ("Pod", name),
        &[container(
            "main",
            &format!("registry.example/{name}:1"),
            Some(&digest_of(name)),
        )],
    )])
}

#[sqlx::test(migrations = false)]
async fn a_report_without_a_valid_client_certificate_is_refused(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "refused", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let control = plane.enrolled("control").await?;
    let earlier = plane.enrolled("renewed").await?;
    // A stream of the earlier certificate, open before the second enrolment: its heartbeat is stored.
    let open = plane
        .port
        .open_reports(&earlier.trust, earlier.identity())?;
    open.send(&heartbeat()).await?;
    let beat = eventually("the earlier certificate's heartbeat", async || {
        let beat = server.running(admin, &earlier.id, None)?.last_heartbeat_at;
        Ok((!beat.is_null()).then_some(beat))
    })
    .await?;
    let renewal = server.new_token(admin, &earlier.id)?;
    let current = plane.enrol(&renewal).await?;
    // The check at each write: the open stream ends at its next report, and that report is not stored.
    open.send(&heartbeat()).await?;
    let ended = open.ended().await?;
    assert!(ended.is_status(PERMISSION_DENIED), "{ended:?}");
    let now = server.running(admin, &earlier.id, None)?.last_heartbeat_at;
    assert_eq!(now, beat, "no heartbeat of the earlier generation");
    let revoked = plane.enrolled("revoked").await?;
    let response = server.revoke_cluster(admin, &revoked.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    // Another CA's certificate that names the control cluster and its generation.
    let (_, generation) = control.certificate.cluster()?;
    let (foreign_der, foreign_key) =
        foreign_identity(&format!("urn:armoury:cluster:{}:{generation}", control.id))?;

    // The control: the port serves the report stream to a valid certificate.
    let stream = plane
        .port
        .open_reports(&control.trust, control.identity())?;
    stream.send(&one_pod("control")).await?;
    eventually("the control report", async || {
        Ok((server.running(admin, &control.id, None)?.rows.len() == 1).then_some(()))
    })
    .await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "the control stream: {ended:?}");

    for (what, identity) in [
        ("no client certificate", None),
        (
            "a certificate of another CA",
            Some((foreign_der.as_slice(), &foreign_key)),
        ),
        ("a certificate of an earlier generation", earlier.identity()),
        ("the certificate of a revoked cluster", revoked.identity()),
    ] {
        let stream = plane.port.open_reports(&control.trust, identity)?;
        stream.send(&one_pod("intruder")).await?;
        let ended = stream.ended().await?;
        assert!(ended.is_refusal(), "{what}: {ended:?}");
    }

    // Without a certificate the port serves HTTP/1.1 only, so this call reaches the handler's own refusal.
    let intruder = one_pod("intruder");
    let ended = plane.port.post_report(&control.trust, &intruder).await?;
    assert!(ended.is_status(UNAUTHENTICATED), "HTTP/1.1: {ended:?}");

    // No refused stream wrote a row: the table holds the control row only.
    let mut sql = plane.store.sql().await?;
    assert_eq!(
        stored_rows(&mut sql).await?,
        1,
        "rows in agentgw.containers"
    );
    for id in [&earlier.id, &revoked.id] {
        assert_eq!(
            server.running(admin, id, None)?.rows,
            Vec::<Value>::new(),
            "{id}"
        );
    }
    // The current certificate of the renewed cluster still reports.
    let stream = plane
        .port
        .open_reports(&current.trust, current.identity())?;
    stream.send(&one_pod("current")).await?;
    eventually("the current certificate's report", async || {
        Ok((server.running(admin, &current.id, None)?.rows.len() == 1).then_some(()))
    })
    .await?;
    assert!(stream.finish().await?.is_ok());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "stale", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("payments").await?;
    let auditor = plane.store.session_for("auditor").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&one_pod("ledger")).await?;
    stream.send(&heartbeat()).await?;
    let before = eventually("the rows and the heartbeat", async || {
        let inventory = server.running(&auditor, &agent.id, None)?;
        let ready = inventory.rows.len() == 1 && !inventory.last_heartbeat_at.is_null();
        Ok(ready.then_some(inventory))
    })
    .await?;
    assert_eq!(
        before.stale_as_of,
        Value::Null,
        "a live cluster is not stale"
    );

    // The revocation ends the open stream at its next heartbeat check.
    let response = server.revoke_cluster(admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let revoked_at: jiff::Timestamp = response.json()?["revoked_at"]
        .as_str()
        .ok_or_else(|| format!("no revoked_at in {}", response.body))?
        .parse()?;
    stream.send(&heartbeat()).await?;
    let ended = stream.ended().await?;
    assert!(
        ended.is_status(PERMISSION_DENIED),
        "the stream of a revoked cluster: {ended:?}"
    );

    // The rows stay, marked stale as of the revocation; a new stream writes nothing.
    let after = server.running(&auditor, &agent.id, None)?;
    let stale: jiff::Timestamp = after
        .stale_as_of
        .as_str()
        .ok_or("no stale_as_of")?
        .parse()?;
    assert_eq!(stale, revoked_at, "stale_as_of is the revocation time");
    assert_eq!(after.lines(), before.lines(), "the rows stay");
    assert_eq!(after.last_heartbeat_at, before.last_heartbeat_at);
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&one_pod("after-revocation")).await?;
    assert!(stream.ended().await?.is_refusal());
    assert_eq!(
        server.running(&auditor, &agent.id, None)?.lines(),
        before.lines()
    );

    let unknown = "/api/v1/clusters/00000000-0000-7000-8000-000000000000/containers";
    let response = server.json_call(&auditor, "GET", unknown, &Value::Null)?;
    assert_eq!(response.status, 404, "{}", response.body);
    assert_eq!(response.error()?.0, "not_found");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_malformed_or_oversized_report_writes_nothing(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "malformed", &[]).await?;
    let agent = plane.enrolled("edge").await?;
    let mut sql = plane.store.sql().await?;

    // Bytes that are not a `Report`: a field whose length runs past the message.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send_frame(frame(&[0x0a, 0xff, 0xff, 0xff, 0x0f, 0x01]))
        .await;
    let ended = stream.finish().await?;
    assert!(ended.is_status(MALFORMED), "a malformed report: {ended:?}");

    // One message above the 16 MiB limit (spec Design Notes): each pod is valid, only the size refuses it.
    let oversized = encode_report(&many_pods(4_300, |index| format!("uid-many-{index}")))?;
    assert!(oversized.len() > 16 << 20, "{} bytes", oversized.len());
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send_frame(frame(&oversized)).await;
    let ended = stream.finish().await?;
    assert!(ended.is_status(OVERSIZED), "an oversized report: {ended:?}");
    assert_eq!(stored_rows(&mut sql).await?, 0, "no row from either report");

    // The control: a valid report on a new stream is stored.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&one_pod("valid")).await?;
    eventually("the control row", async || {
        Ok((stored_rows(&mut sql).await? == 1).then_some(()))
    })
    .await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "the control stream: {ended:?}");

    // A valid report above tonic's default limit of 4 MiB is stored: the limit is the 16 MiB of the port.
    // NOTE: one pod UID throughout keeps the write to one row, so the shared test database stays quick.
    let large = encode_report(&many_pods(1_300, |_| "uid-many".to_owned()))?;
    assert!(
        (5 << 20..16 << 20).contains(&large.len()),
        "{} bytes",
        large.len()
    );
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send_frame(frame(&large)).await;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "a report of 5 MiB: {ended:?}");
    assert_eq!(stored_rows(&mut sql).await?, 1 + 1, "the one row of 5 MiB");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_bad_page_of_running_containers_is_refused(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "pages", &[]).await?;
    let agent = plane.enrolled("paged").await?;
    let auditor = plane.store.session_for("auditor").await?;
    let bad_queries = [
        "cursor=not-a-cursor",
        "cursor=W10",
        "limit=0",
        "limit=501",
        "namespace=%00",
    ];
    for bad in bad_queries {
        let path = format!("/api/v1/clusters/{}/containers?{bad}", agent.id);
        let response = plane
            .server
            .json_call(&auditor, "GET", &path, &Value::Null)?;
        assert_eq!(response.status, 400, "{bad}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request");
    }
    Ok(())
}
