//! Story 3.2 heartbeat test (`test-db` step, served binary, gRPC client; AC 3): each heartbeat records
//! its time for the certificate's cluster, and heartbeats keep the stream open.

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, eventually, heartbeat, pod, snapshot},
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};

/// The database's `now()` in whole microseconds: the stored time of a heartbeat is its clock's.
async fn database_now(sql: &mut PgConnection) -> TestResult<jiff::Timestamp> {
    let now: i64 = query_scalar("SELECT floor(extract(epoch FROM now()) * 1000000)::bigint")
        .fetch_one(sql)
        .await?;
    Ok(jiff::Timestamp::from_microsecond(now)?)
}

#[sqlx::test(migrations = false)]
async fn a_heartbeat_records_its_time(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "heartbeat", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("edge").await?;
    let quiet = plane.enrolled("quiet").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    let only = pod(
        "uid-edge",
        "edge",
        "edge",
        ("Pod", "edge"),
        &[container("app", "registry.example/app:1", None)],
    );
    stream.send(&snapshot(&[only])).await?;
    // The stored snapshot shows that the stream is served; a snapshot is no heartbeat.
    let served = eventually("the snapshot's row", async || {
        let inventory = server.running(admin, &agent.id, None)?;
        Ok((!inventory.rows.is_empty()).then_some(inventory))
    })
    .await?;
    assert_eq!(served.last_heartbeat_at, Value::Null, "no heartbeat yet");

    let mut sql = plane.store.sql().await?;
    let before = database_now(&mut sql).await?;
    stream.send(&heartbeat()).await?;
    let first = eventually("the first heartbeat", async || {
        let beat = &server.running(admin, &agent.id, None)?.last_heartbeat_at;
        Ok(beat
            .as_str()
            .map(str::parse::<jiff::Timestamp>)
            .transpose()?)
    })
    .await?;
    let after = database_now(&mut sql).await?;
    assert!(
        before <= first && first <= after,
        "{before} <= {first} <= {after}"
    );

    // Each heartbeat moves the time on; the stream stays open between them.
    let later = eventually("a later heartbeat", async || {
        stream.send(&heartbeat()).await?;
        let beat = &server.running(admin, &agent.id, None)?.last_heartbeat_at;
        let beat = beat
            .as_str()
            .map(str::parse::<jiff::Timestamp>)
            .transpose()?;
        Ok(beat.filter(|beat| *beat > first))
    })
    .await?;
    assert!(later > first);
    assert_eq!(
        server.running(admin, &quiet.id, None)?.last_heartbeat_at,
        Value::Null,
        "the heartbeat belongs to the certificate's cluster only"
    );
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "heartbeats do not end the stream: {ended:?}");
    Ok(())
}
