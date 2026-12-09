//! Story 3.2 heartbeat test (`test-db` step, served binary, gRPC client; AC 3): each heartbeat records
//! its time for the certificate's cluster, and heartbeats keep the stream open.

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{eventually, heartbeat, snapshot},
};
use serde_json::Value;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn a_heartbeat_records_its_time(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "heartbeat", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("edge").await?;
    let quiet = plane.enrolled("quiet").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&snapshot(&[])).await?;
    assert_eq!(
        server.running(admin, &agent.id, None)?.last_heartbeat_at,
        Value::Null,
        "no heartbeat yet"
    );

    let before = jiff::Timestamp::now();
    stream.send(&heartbeat()).await?;
    let first = eventually("the first heartbeat", async || {
        let beat = &server.running(admin, &agent.id, None)?.last_heartbeat_at;
        Ok(beat
            .as_str()
            .map(str::parse::<jiff::Timestamp>)
            .transpose()?)
    })
    .await?;
    let after = jiff::Timestamp::now();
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
