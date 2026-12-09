//! Story 3.3 connection states (`test-db` step, served binary; AC 3): a quiet cluster reads `stale`,
//! then `disconnected`, with its last-seen time; its rows stay and read stale as of that time. The two
//! thresholds are settings.

use std::time::Duration;

use crate::blackbox::{
    Settings, TestResult,
    clusters::{Agent, Plane},
    running::{container, eventually, heartbeat, pod, snapshot},
};
use serde_json::Value;
use sqlx::{PgPool, query_scalar};

const STALE_AFTER: &str = "ARMOURY_AGENT_STALE_AFTER";
const DISCONNECTED_AFTER: &str = "ARMOURY_AGENT_DISCONNECTED_AFTER";

/// Sends a snapshot of one pod and a heartbeat on a new stream, and ends it.
async fn report(plane: &Plane, agent: &Agent) -> TestResult {
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    let only = pod(
        "uid-web",
        "shop",
        "web",
        ("Pod", "web"),
        &[container("app", "registry.example/web:1", None)],
    );
    stream.send(&snapshot(&[only])).await?;
    stream.send(&heartbeat()).await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");
    Ok(())
}

/// Moves the cluster's last heartbeat to `seconds` before the database's now; returns it as stored.
async fn quiet_for(plane: &Plane, agent: &Agent, seconds: u32) -> TestResult<jiff::Timestamp> {
    let mut sql = plane.store.sql().await?;
    let moved: i64 = query_scalar(
        "UPDATE agentgw.heartbeats SET last_heartbeat_at = now() - make_interval(secs => $2) \
         WHERE cluster_id = $1::uuid \
         RETURNING floor(extract(epoch FROM last_heartbeat_at) * 1000000)::bigint",
    )
    .bind(&agent.id)
    .bind(f64::from(seconds))
    .fetch_one(&mut sql)
    .await?;
    Ok(jiff::Timestamp::from_microsecond(moved)?)
}

/// `connection`, `last_seen_at` and the containers' `stale_as_of` of the cluster, and its row count.
fn state(plane: &Plane, agent: &Agent) -> TestResult<(Value, Value, Value, usize)> {
    let cluster = plane.server.cluster(&plane.admin, &agent.id)?;
    let inventory = plane.server.running(&plane.admin, &agent.id, None)?;
    Ok((
        cluster["connection"].clone(),
        cluster["last_seen_at"].clone(),
        inventory.stale_as_of,
        inventory.rows.len(),
    ))
}

/// The JSON time of `at`, as the API compares: a timestamp parsed from it.
fn time(value: &Value) -> Option<jiff::Timestamp> {
    value.as_str().and_then(|text| text.parse().ok())
}

#[sqlx::test(migrations = false)]
async fn a_quiet_cluster_is_stale_then_disconnected_and_keeps_its_rows(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "states", &[]).await?;
    let pending = plane.server.create_cluster(&plane.admin, "pending")?;
    let shown = plane.server.cluster(&plane.admin, &pending.id)?;
    assert_eq!(
        shown["connection"],
        Value::Null,
        "a pending cluster has no connection"
    );

    let agent = plane.enrolled("prod-eu-west").await?;
    let (connection, seen, _, _) = state(&plane, &agent)?;
    assert_eq!(
        connection, "disconnected",
        "enrolled without a heartbeat yet"
    );
    assert_eq!(seen, Value::Null);

    report(&plane, &agent).await?;
    let (connection, seen, stale_as_of, rows) = state(&plane, &agent)?;
    assert_eq!(connection, "reporting");
    assert!(time(&seen).is_some(), "last_seen_at: {seen}");
    assert_eq!((stale_as_of, rows), (Value::Null, 1));

    // Past the 5 min default: stale, as of the last heartbeat; the rows stay.
    let last = quiet_for(&plane, &agent, 6 * 60).await?;
    let (connection, seen, stale_as_of, rows) = state(&plane, &agent)?;
    assert_eq!(connection, "stale");
    assert_eq!(time(&seen), Some(last));
    assert_eq!(
        time(&stale_as_of),
        Some(last),
        "the rows read stale as of it"
    );
    assert_eq!(rows, 1, "a stale cluster keeps its rows");
    let still = quiet_for(&plane, &agent, 59 * 60).await?;
    assert_eq!(
        state(&plane, &agent)?.0,
        "stale",
        "until the 60 min default"
    );

    // Past the 60 min default: disconnected; the rows still stay.
    let last = quiet_for(&plane, &agent, 61 * 60).await?;
    assert!(last < still);
    let (connection, seen, stale_as_of, rows) = state(&plane, &agent)?;
    assert_eq!(connection, "disconnected");
    assert_eq!(time(&seen), Some(last));
    assert_eq!(time(&stale_as_of), Some(last));
    assert_eq!(rows, 1, "a disconnected cluster keeps its rows");

    // A heartbeat again: reporting, and the rows are current.
    report(&plane, &agent).await?;
    let (connection, seen, stale_as_of, _) = state(&plane, &agent)?;
    assert_eq!(connection, "reporting");
    assert!(time(&seen).is_some_and(|seen| seen > last));
    assert_eq!(stale_as_of, Value::Null);

    // A revoked cluster has no connection; its rows read stale as of the revocation.
    let revoked = plane
        .server
        .revoke_cluster(&plane.admin, &agent.id)?
        .json()?;
    let (connection, _, stale_as_of, rows) = state(&plane, &agent)?;
    assert_eq!(connection, Value::Null);
    assert_eq!(time(&stale_as_of), time(&revoked["revoked_at"]));
    assert_eq!(rows, 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_thresholds_are_settings(superuser: PgPool) -> TestResult {
    let env = [(STALE_AFTER, "1m"), (DISCONNECTED_AFTER, "2m")];
    let plane = Plane::start(&superuser, "thresholds", &env).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    report(&plane, &agent).await?;
    eventually("reporting", async || {
        Ok((state(&plane, &agent)?.0 == "reporting").then_some(()))
    })
    .await?;
    quiet_for(&plane, &agent, 90).await?;
    assert_eq!(state(&plane, &agent)?.0, "stale", "after 1m");
    quiet_for(&plane, &agent, 3 * 60).await?;
    assert_eq!(state(&plane, &agent)?.0, "disconnected", "after 2m");

    // An invalid pair refuses the start.
    for (stale, disconnected, named) in [
        ("10m", "5m", DISCONNECTED_AFTER),
        ("30s", "60m", STALE_AFTER),
        ("5m", "721h", DISCONNECTED_AFTER),
    ] {
        let mut settings = Settings::without_database("http://127.0.0.1:9")?;
        settings.serve_env = vec![
            (STALE_AFTER, Some(stale.to_owned())),
            (DISCONNECTED_AFTER, Some(disconnected.to_owned())),
        ];
        let finished = settings.serve_to_exit(Duration::from_secs(30))?;
        assert_ne!(finished.code, Some(0), "{stale} {disconnected}");
        assert!(
            finished.output.contains(named),
            "{stale} {disconnected}: {}",
            finished.output
        );
    }
    Ok(())
}
