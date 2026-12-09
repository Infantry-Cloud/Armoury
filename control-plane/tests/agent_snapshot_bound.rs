//! Story 3.3 snapshot bound (`test-db` step, served binary; AC 2): at most two snapshots reconcile at a
//! time, and heartbeats are never held behind them.

use std::time::Duration;

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, digest_of, eventually, heartbeat, pod, snapshot},
};
use serde_json::Value;
use sqlx::{Connection, PgPool, query_scalar};
use uuid::Uuid;

/// A snapshot of one pod named `name`, with a digest.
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

#[sqlx::test(migrations = false)]
async fn a_third_snapshot_waits_for_a_slot_while_heartbeats_pass(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "bound", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let held = [
        plane.enrolled("held-1").await?,
        plane.enrolled("held-2").await?,
    ];
    let third = plane.enrolled("third").await?;
    let beating = plane.enrolled("beating").await?;

    // Two snapshots take both slots, then wait on the cluster rows that this transaction locks.
    let mut locker = plane.store.sql().await?;
    let mut lock = locker.begin().await?;
    let ids: Vec<Uuid> = held
        .iter()
        .map(|agent| agent.id.parse())
        .collect::<Result<_, _>>()?;
    sqlx::query("SELECT id FROM agentgw.clusters WHERE id = ANY($1) FOR UPDATE")
        .bind(&ids)
        .execute(&mut *lock)
        .await?;
    let mut streams = Vec::new();
    for (agent, name) in held.iter().zip(["held-a", "held-b"]) {
        let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
        stream.send(&one_pod(name)).await?;
        streams.push(stream);
    }
    let mut watcher = plane.store.sql().await?;
    eventually("both snapshots wait on the locked rows", async || {
        let waiting: i64 = query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() \
             AND wait_event_type = 'Lock' AND query LIKE '%FOR UPDATE%'",
        )
        .fetch_one(&mut watcher)
        .await?;
        Ok((waiting == 2).then_some(()))
    })
    .await?;

    let waiting = plane.port.open_reports(&third.trust, third.identity())?;
    waiting.send(&one_pod("third")).await?;
    let beats = plane
        .port
        .open_reports(&beating.trust, beating.identity())?;
    beats.send(&heartbeat()).await?;
    eventually("a heartbeat passes the busy slots", async || {
        let beat = server.running(admin, &beating.id, None)?.last_heartbeat_at;
        Ok((beat != Value::Null).then_some(()))
    })
    .await?;
    // NOTE: a heartbeat sent after the third snapshot is stored; the snapshot of an unlocked cluster is not.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        server.running(admin, &third.id, None)?.rows.is_empty(),
        "the third snapshot waits: two reconcile at a time"
    );

    lock.rollback().await?;
    for agent in held.iter().chain([&third]) {
        eventually("each snapshot is stored after the slots free", async || {
            let rows = server.running(admin, &agent.id, None)?.rows;
            Ok((rows.len() == 1).then_some(()))
        })
        .await?;
    }
    for stream in streams.into_iter().chain([waiting, beats]) {
        let ended = stream.finish().await?;
        assert!(ended.is_ok(), "{ended:?}");
    }
    Ok(())
}
