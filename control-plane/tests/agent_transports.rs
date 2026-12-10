//! Story 3.4 transports (`test-db` step, served binary; AC 1, AC 3): the newest stream of a cluster
//! serves, whichever transport opened it, and each heartbeat records its transport on the cluster.

use crate::blackbox::{
    TestResult,
    clusters::{Agent, Plane},
    running::{deployment_pod, eventually, heartbeat, one_deployment, snapshot},
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_scalar};

const ABORTED: u32 = 10;

#[sqlx::test(migrations = false)]
async fn a_newer_stream_on_either_transport_ends_the_older(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "newest", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let first = one_deployment;
    let shown = async |name: &str| {
        eventually(name, async || {
            Ok((plane.pods(&agent)? == [name]).then_some(()))
        })
        .await
    };

    // A long-poll session ends an older gRPC stream as ABORTED.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&first("grpc-1")).await?;
    shown("grpc-1").await?;
    let older = plane.port.poller(&agent.trust, agent.identity())?;
    let older_session = older.send("", &first("poll-1")).await?.session()?;
    assert_eq!(plane.pods(&agent)?, ["poll-1"]);
    stream.send(&first("stale-grpc")).await?;
    let ended = stream.ended().await?;
    assert!(ended.is_status(ABORTED), "{ended:?}");

    // A newer long-poll session ends an older one with 409.
    let newer = plane.port.poller(&agent.trust, agent.identity())?;
    let newer_session = newer.send("", &first("poll-2")).await?.session()?;
    assert_ne!(newer_session, older_session);
    let replaced = older.send(&older_session, &heartbeat()).await?;
    assert!(replaced.is_status(409), "{replaced:?}");

    // A newer gRPC stream ends a long-poll session with 409.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&first("grpc-2")).await?;
    shown("grpc-2").await?;
    let replaced = newer.send(&newer_session, &heartbeat()).await?;
    assert!(replaced.is_status(409), "{replaced:?}");

    // No replaced stream stored a report: no heartbeat arrived, and the newest snapshot stays.
    assert_eq!(plane.last_heartbeat(&agent)?, Value::Null);
    assert_eq!(plane.pods(&agent)?, ["grpc-2"]);
    stream.send(&heartbeat()).await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "the newest stream serves on: {ended:?}");
    assert_ne!(plane.last_heartbeat(&agent)?, Value::Null);
    Ok(())
}

/// `transport` and `last_seen_at` of the cluster as `listClusters` shows it.
fn seen(plane: &Plane, agent: &Agent) -> TestResult<(Value, Value)> {
    let cluster = plane.server.cluster(&plane.admin, &agent.id)?;
    Ok((
        cluster["transport"].clone(),
        cluster["last_seen_at"].clone(),
    ))
}

/// The transport stored with the cluster's last heartbeat.
async fn stored_transport(sql: &mut PgConnection, agent: &Agent) -> TestResult<String> {
    let statement = "SELECT transport::text FROM agentgw.heartbeats WHERE cluster_id = $1::uuid";
    Ok(query_scalar(statement)
        .bind(&agent.id)
        .fetch_one(sql)
        .await?)
}

#[sqlx::test(migrations = false)]
async fn each_transport_is_recorded_on_the_cluster(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "transport", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let quiet = plane.enrolled("quiet").await?;
    let first = snapshot(&[deployment_pod("web", "registry.example/web:1", "web-1")]);
    let transport_is = async |expected: &str| {
        eventually(expected, async || {
            Ok((seen(&plane, &agent)?.0 == expected).then_some(()))
        })
        .await
    };
    assert_eq!(
        seen(&plane, &agent)?,
        (Value::Null, Value::Null),
        "no transport before the first heartbeat"
    );

    // A heartbeat on the gRPC stream.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&first).await?;
    stream.send(&heartbeat()).await?;
    transport_is("grpc").await?;
    assert_ne!(seen(&plane, &agent)?.1, Value::Null, "with last_seen_at");
    let mut sql = plane.store.sql().await?;
    assert_eq!(stored_transport(&mut sql, &agent).await?, "grpc");

    // A long-poll snapshot is no heartbeat; the heartbeat of the session changes the transport.
    let poller = plane.port.poller(&agent.trust, agent.identity())?;
    let session = poller
        .send("", &first)
        .await?
        .session()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;
    assert_eq!(seen(&plane, &agent)?.0, "grpc", "set by a heartbeat only");
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );
    assert_eq!(seen(&plane, &agent)?.0, "long_poll");
    assert_eq!(stored_transport(&mut sql, &agent).await?, "long_poll");

    // Back on gRPC, as after the proxy rule is fixed.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&first).await?;
    stream.send(&heartbeat()).await?;
    transport_is("grpc").await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");

    assert_eq!(seen(&plane, &quiet)?.0, Value::Null, "the other cluster");
    // The previous binary's heartbeat names no transport (an upgrade or a rollback): migration 0021.
    let previous =
        "INSERT INTO agentgw.heartbeats (cluster_id, last_heartbeat_at) VALUES ($1::uuid, now())";
    query(previous).bind(&quiet.id).execute(&mut sql).await?;
    assert_eq!(stored_transport(&mut sql, &quiet).await?, "grpc");
    assert_eq!(seen(&plane, &quiet)?.0, "grpc");
    // The column holds only the two transports.
    let invalid = query("UPDATE agentgw.heartbeats SET transport = 'carrier-pigeon'")
        .execute(&mut sql)
        .await;
    assert!(invalid.is_err(), "any text is stored as a transport");
    assert_eq!(stored_transport(&mut sql, &agent).await?, "grpc");
    Ok(())
}
