//! Story 3.3 reconnect tests (`test-db` step, served binary, gRPC client; AC 1, AC 2, DW-118,
//! DW-129): a snapshot after a restart reconciles the stored rows, repeated storms of ten clusters
//! reconnecting at once leave the REST API responsive, and SIGTERM ends report streams as
//! `UNAVAILABLE`.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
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
/// Storms repeat until the readers made this many requests, so the p95 is not the slowest one.
const MIN_READS: usize = 100;
const STORMS_WITHIN: Duration = Duration::from_secs(300);
/// How `check/test-db` reaches the test database; a p95 through `port-forward` measures the tunnel.
const ACCESS: &str = "ARMOURY_TEST_DB_ACCESS";

/// Times `GET` on `paths` in turn until `done`, and counts each request in `made`; each answer
/// must be 200.
async fn read_until(
    done: Arc<AtomicBool>,
    made: Arc<AtomicUsize>,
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
        made.fetch_add(1, Ordering::SeqCst);
        if status != 200 {
            return Err(format!("GET {path} answered {status}").into());
        }
    }
    Ok(timings)
}

/// The full snapshot of storm `round`: new pod UIDs, so each storm ends and adds every row.
fn storm_snapshot(round: usize) -> Value {
    let pods: Vec<Value> = (0..CONTAINERS)
        .map(|index| {
            let name = format!("web-{round}-{index}");
            one(&name, "registry.example/web:1", &name)
        })
        .collect();
    snapshot(&pods)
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
    let ids: Vec<String> = agents.iter().map(|agent| agent.id.clone()).collect();
    let (done, made) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicUsize::new(0)),
    );
    let reading = readers(&plane, &ids, &done, &made);

    // Each storm: every agent reconnects and sends its full snapshot at the same moment, as after a
    // control-plane restart; storms repeat while the readers time the API.
    let started = Instant::now();
    let mut rounds = 0;
    loop {
        let full = storm_snapshot(rounds);
        let mut streams = Vec::new();
        for agent in &agents {
            streams.push(plane.port.open_reports(&agent.trust, agent.identity())?);
        }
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
        rounds += 1;
        // A reader that stopped (a failed read) ends the storms; `collected` gives its error.
        let stopped = reading.iter().any(tokio::task::JoinHandle::is_finished);
        if stopped || made.load(Ordering::SeqCst) >= MIN_READS || started.elapsed() > STORMS_WITHIN
        {
            break;
        }
    }
    done.store(true, Ordering::SeqCst);
    let mut timings = collected(reading).await?;

    let mut sql = plane.store.sql().await?;
    let open: i64 = query_scalar("SELECT count(*) FROM agentgw.containers WHERE ended_at IS NULL")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        open,
        i64::try_from(CLUSTER_COUNT * CONTAINERS)?,
        "the last snapshot is open"
    );
    let ended: i64 =
        query_scalar("SELECT count(*) FROM agentgw.containers WHERE ended_at IS NOT NULL")
            .fetch_one(&mut sql)
            .await?;
    assert_eq!(
        ended,
        i64::try_from((rounds - 1) * CLUSTER_COUNT * CONTAINERS)?,
        "each storm ends the rows of the one before"
    );
    assert!(
        timings.len() >= MIN_READS,
        "{} requests in {rounds} storms within {STORMS_WITHIN:?}",
        timings.len()
    );
    timings.sort();
    let p95 = timings[(timings.len() * 95).div_ceil(100) - 1];
    let summary = format!(
        "API p95 {p95:?} over {} requests in {rounds} storms; slowest {:?}",
        timings.len(),
        timings.last().copied().unwrap_or_default()
    );
    // NOTE: through `kubectl port-forward` every statement pays the tunnel (1 to 2.5 s an idle read in CI
    // run 50873461477), so the bound holds only with the database in the cluster (DW-129).
    eprintln!("{summary}");
    match std::env::var(ACCESS).as_deref() {
        Ok("pod-ip") => assert!(p95 < Duration::from_secs(1), "{summary}"),
        _ if std::env::var_os("CI").is_some() => {
            return Err(format!(
                "CI must reach the test database by Pod IP ({ACCESS}=pod-ip): {summary}"
            )
            .into());
        }
        _ => eprintln!("the 1 s bound is checked only with {ACCESS}=pod-ip"),
    }
    Ok(())
}

/// `READERS` readers of `/api/v1/clusters` and a cluster's containers, until `done`.
fn readers(
    plane: &Plane,
    ids: &[String],
    done: &Arc<AtomicBool>,
    made: &Arc<AtomicUsize>,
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
                made.clone(),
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
