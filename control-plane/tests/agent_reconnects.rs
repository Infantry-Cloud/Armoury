//! Story 3.3 reconnect tests (`test-db` step, served binary, gRPC client; AC 1, AC 2, DW-118): a
//! snapshot after a restart reconciles the stored rows, ten clusters reconnecting at once leave the
//! REST API responsive, and SIGTERM ends report streams as `UNAVAILABLE`.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::blackbox::{
    TestResult,
    auth::COOKIE,
    becomes_true,
    clusters::{CLUSTERS, Plane},
    running::{container, digest_of, eventually, expected_lines as lines, pod, snapshot},
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};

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

/// A one-container pod `uid` that runs `image` at the digest of `seed`.
fn one(uid: &str, image: &str, seed: &str) -> Value {
    let digest = digest_of(seed);
    pod(
        uid,
        "shop",
        uid,
        ("Deployment", uid),
        &[container("app", image, Some(&digest))],
    )
}

#[sqlx::test(migrations = false)]
async fn a_snapshot_after_a_restart_adds_updates_and_ends_rows(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "reconnect", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(&[
            one("web", "registry.example/web:1", "web-1"),
            one("report", "registry.example/report:1", "report"),
        ]))
        .await?;
    eventually("the first snapshot's rows", async || {
        let rows = plane.server.running(&plane.admin, &agent.id, None)?.rows;
        Ok((rows.len() == 2).then_some(()))
    })
    .await?;

    // The control plane stops; the agent's stream breaks and the rows stay.
    let plane = plane.restart(|_| {})?;
    let broken = stream.ended().await?;
    assert!(!broken.is_ok(), "the restart breaks the stream: {broken:?}");
    let kept = plane.server.running(&plane.admin, &agent.id, None)?;
    assert_eq!(kept.rows.len(), 2, "the rows stay through the restart");

    // The agent's new stream opens with a snapshot of a new list: one pod changed, one ended, one new.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(&[
            one("web", "registry.example/web:2", "web-2"),
            one("cache", "registry.example/cache:1", "cache"),
        ]))
        .await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");
    let (web, cache) = (digest_of("web-2"), digest_of("cache"));
    assert_eq!(
        plane.server.running(&plane.admin, &agent.id, None)?.lines(),
        lines(&[
            (
                "shop/web/app",
                "Deployment/web",
                "registry.example/web:2",
                Some(&web)
            ),
            (
                "shop/cache/app",
                "Deployment/cache",
                "registry.example/cache:1",
                Some(&cache)
            ),
        ])
    );
    let mut sql = plane.store.sql().await?;
    assert_eq!(
        rows_of(&mut sql, "web").await?,
        (1, 1),
        "updated: ended and opened"
    );
    assert_eq!(
        rows_of(&mut sql, "report").await?,
        (0, 1),
        "ended, never deleted"
    );
    assert_eq!(rows_of(&mut sql, "cache").await?, (1, 0), "added");
    Ok(())
}

/// Clusters that reconnect at once, and the running containers in each one's snapshot.
const CLUSTER_COUNT: usize = 10;
const CONTAINERS: usize = 500;
const READERS: usize = 4;

/// Times `GET` on `paths` in turn until `done`; each answer must be 200.
async fn read_until(
    done: Arc<AtomicBool>,
    base: String,
    cookie: String,
    paths: Vec<String>,
) -> TestResult<Vec<Duration>> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()?;
    let mut timings = Vec::new();
    for path in paths.iter().cycle() {
        if done.load(Ordering::SeqCst) {
            break;
        }
        let started = Instant::now();
        let response = client
            .get(format!("{base}{path}"))
            .header("Cookie", &cookie)
            .send()
            .await?;
        let status = response.status();
        response.bytes().await?;
        timings.push(started.elapsed());
        if status != 200 {
            return Err(format!("GET {path} answered {status}").into());
        }
    }
    Ok(timings)
}

#[sqlx::test(migrations = false)]
async fn ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "storm", &[]).await?;
    let mut agents = Vec::new();
    for index in 0..CLUSTER_COUNT {
        agents.push(plane.enrolled(&format!("cluster-{index}")).await?);
    }
    let pods: Vec<Value> = (0..CONTAINERS)
        .map(|index| {
            let name = format!("web-{index}");
            one(&name, "registry.example/web:1", &name)
        })
        .collect();
    let full = snapshot(&pods);
    let mut streams = Vec::new();
    for agent in &agents {
        streams.push(plane.port.open_reports(&agent.trust, agent.identity())?);
    }

    let ids: Vec<String> = agents.iter().map(|agent| agent.id.clone()).collect();
    let reading = |done: &Arc<AtomicBool>| readers(&plane, &ids, done);

    // The same readers on an idle control plane first: what the test network alone costs.
    let done = Arc::new(AtomicBool::new(false));
    let idle = reading(&done);
    tokio::time::sleep(Duration::from_secs(3)).await;
    done.store(true, Ordering::SeqCst);
    let floor = median(collected(idle).await?);

    // Every agent sends its full snapshot at the same moment, as after a control-plane restart.
    let done = Arc::new(AtomicBool::new(false));
    let storm = reading(&done);
    for stream in &streams {
        stream.send(&full).await?;
    }
    let finished: Vec<_> = streams
        .into_iter()
        .map(|stream| tokio::spawn(stream.finish()))
        .collect();
    for finish in finished {
        let ended = finish.await??;
        assert!(ended.is_ok(), "each snapshot is stored: {ended:?}");
    }
    done.store(true, Ordering::SeqCst);
    let mut timings = collected(storm).await?;

    let mut sql = plane.store.sql().await?;
    let stored: i64 =
        query_scalar("SELECT count(*) FROM agentgw.containers WHERE ended_at IS NULL")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(stored, i64::try_from(CLUSTER_COUNT * CONTAINERS)?);
    assert!(
        timings.len() >= 8,
        "the readers ran during the reconnects: {} requests",
        timings.len()
    );
    timings.sort();
    let p95 = timings[(timings.len() * 95).div_ceil(100) - 1];
    // NOTE: the test database is reached through `kubectl port-forward` (about 60 ms a statement,
    // so about 450 ms a request here), which an in-cluster database does not add; the idle median
    // takes it out (DW-129). The bound itself has its own test: `agent_snapshot_bound.rs`.
    assert!(
        p95.saturating_sub(floor) < Duration::from_secs(1),
        "API p95 {p95:?} over {} requests, {floor:?} of it the idle test network; all: {timings:?}",
        timings.len(),
    );
    Ok(())
}

/// `READERS` readers of `/api/v1/clusters` and a cluster's containers, until `done`.
fn readers(
    plane: &Plane,
    ids: &[String],
    done: &Arc<AtomicBool>,
) -> Vec<tokio::task::JoinHandle<TestResult<Vec<Duration>>>> {
    let base = format!("http://{}", plane.server.addr);
    let cookie = format!("{COOKIE}={}", plane.admin);
    (0..READERS)
        .map(|reader| {
            let id = &ids[reader % ids.len()];
            let paths = vec![
                CLUSTERS.to_owned(),
                format!("{CLUSTERS}/{id}/containers?limit=100"),
            ];
            tokio::spawn(read_until(
                done.clone(),
                base.clone(),
                cookie.clone(),
                paths,
            ))
        })
        .collect()
}

async fn collected(
    readers: Vec<tokio::task::JoinHandle<TestResult<Vec<Duration>>>>,
) -> TestResult<Vec<Duration>> {
    let mut timings = Vec::new();
    for reader in readers {
        timings.extend(reader.await??);
    }
    Ok(timings)
}

fn median(mut timings: Vec<Duration>) -> Duration {
    timings.sort();
    timings.get(timings.len() / 2).copied().unwrap_or_default()
}

#[sqlx::test(migrations = false)]
async fn sigterm_ends_report_streams_as_unavailable(superuser: PgPool) -> TestResult {
    let mut plane = Plane::start(&superuser, "sigterm", &[]).await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(&[one("web", "registry.example/web:1", "web")]))
        .await?;
    eventually("the stream is served", async || {
        let rows = plane.server.running(&plane.admin, &agent.id, None)?.rows;
        Ok((!rows.is_empty()).then_some(()))
    })
    .await?;

    plane.server.terminate()?;
    let ended = stream.ended().await?;
    assert!(
        ended.is_status(14),
        "the stream ends as UNAVAILABLE, so the agent reconnects: {ended:?}\n{}",
        plane.server.log()
    );
    let addr = plane.port.addr;
    let closed = becomes_true(Duration::from_secs(10), || {
        Ok(std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_err())
    })?;
    assert!(closed, "the agent port closes within 10 s");
    assert!(
        plane.server.exits_within(Duration::from_secs(20))?,
        "the control plane exits after the drain:\n{}",
        plane.server.log()
    );
    Ok(())
}
