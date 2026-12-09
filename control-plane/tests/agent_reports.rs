//! Story 3.2 report tests (`test-db` step, served binary, gRPC client; AC 2, AC 3): snapshots and deltas
//! keep the cluster's running inventory, and an unresolved container stays.

use std::collections::BTreeSet;

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, delta, digest_of, eventually, pod, snapshot},
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query_scalar};

/// The open and the ended rows of one pod, from the table itself: the API shows open rows only.
async fn rows_of(sql: &mut PgConnection, pod_uid: &str) -> TestResult<(i64, i64)> {
    let open = query_scalar(
        "SELECT count(*) FROM agentgw.containers WHERE pod_uid = $1 AND ended_at IS NULL",
    )
    .bind(pod_uid)
    .fetch_one(&mut *sql)
    .await?;
    let ended = query_scalar(
        "SELECT count(*) FROM agentgw.containers WHERE pod_uid = $1 AND ended_at IS NOT NULL",
    )
    .bind(pod_uid)
    .fetch_one(&mut *sql)
    .await?;
    Ok((open, ended))
}

/// The expected rows as `Inventory::lines` gives them: place, workload, image and digest (none: unresolved).
fn lines(expected: &[(&str, &str, &str, Option<&str>)]) -> Vec<String> {
    let mut lines: Vec<String> = expected
        .iter()
        .map(|(place, workload, image, digest)| {
            let (digest, unresolved) = match digest {
                Some(digest) => (*digest, false),
                None => ("<none>", true),
            };
            format!("{place} {workload} {image} {digest} {unresolved}")
        })
        .collect();
    lines.sort();
    lines
}

#[sqlx::test(migrations = false)]
async fn a_snapshot_and_deltas_update_the_running_inventory(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "inventory", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("prod-eu-west").await?;
    let bystander = plane.enrolled("prod-us-east").await?;
    let auditor = plane.store.session_for("auditor").await?;
    let (web, sidecar, report, shell, rolled) = (
        digest_of("web"),
        digest_of("sidecar"),
        digest_of("report"),
        digest_of("shell"),
        digest_of("web-2"),
    );
    let web_pod = pod(
        "uid-web",
        "shop",
        "web-7d9f-abcde",
        ("Deployment", "web"),
        &[
            container("app", "registry.example/shop/web:1.4", Some(&web)),
            container("proxy", "registry.example/mesh/proxy:2.0", Some(&sidecar)),
        ],
    );
    let report_pod = pod(
        "uid-report",
        "batch",
        "report-28911-xyz",
        ("CronJob", "report"),
        &[container(
            "run",
            "registry.example/batch/report:3",
            Some(&report),
        )],
    );
    let debug_pod = pod(
        "uid-debug",
        "shop",
        "debug",
        ("Pod", "debug"),
        &[container(
            "shell",
            "registry.example/tools/shell:1",
            Some(&shell),
        )],
    );

    // The first stream sends its snapshot: one row per running container, under the certificate's cluster.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(&[
            web_pod.clone(),
            report_pod.clone(),
            debug_pod.clone(),
        ]))
        .await?;
    let first = lines(&[
        (
            "shop/web-7d9f-abcde/app",
            "Deployment/web",
            "registry.example/shop/web:1.4",
            Some(&web),
        ),
        (
            "shop/web-7d9f-abcde/proxy",
            "Deployment/web",
            "registry.example/mesh/proxy:2.0",
            Some(&sidecar),
        ),
        (
            "batch/report-28911-xyz/run",
            "CronJob/report",
            "registry.example/batch/report:3",
            Some(&report),
        ),
        (
            "shop/debug/shell",
            "Pod/debug",
            "registry.example/tools/shell:1",
            Some(&shell),
        ),
    ]);
    let seen = eventually("the snapshot's four rows", async || {
        let inventory = server.running(&auditor, &agent.id, None)?;
        Ok((inventory.rows.len() >= first.len()).then_some(inventory))
    })
    .await?;
    assert_eq!(seen.lines(), first, "{:#?}", seen.rows);
    let distinct: BTreeSet<String> = seen.lines().into_iter().collect();
    assert_eq!(
        distinct.len(),
        seen.rows.len(),
        "no row repeats across pages"
    );
    assert_eq!(
        server.running(admin, &bystander.id, None)?.rows,
        Vec::<Value>::new(),
        "the report belongs to the certificate's cluster only"
    );
    let batch = server.running(&auditor, &agent.id, Some("batch"))?;
    assert_eq!(
        batch.lines(),
        lines(&[(
            "batch/report-28911-xyz/run",
            "CronJob/report",
            "registry.example/batch/report:3",
            Some(&report)
        )]),
        "the namespace filter"
    );

    let mut sql = plane.store.sql().await?;
    let debug_seen_at: String = query_scalar(
        "SELECT first_seen_at::text FROM agentgw.containers WHERE pod_uid = 'uid-debug'",
    )
    .fetch_one(&mut sql)
    .await?;

    // A delta replaces a changed pod's rows and ends the rows of a pod that is gone.
    let changed = pod(
        "uid-web",
        "shop",
        "web-7d9f-abcde",
        ("Deployment", "web"),
        &[
            container("app", "registry.example/shop/web:1.5", Some(&rolled)),
            container("proxy", "registry.example/mesh/proxy:2.0", Some(&sidecar)),
        ],
    );
    stream.send(&delta(&[changed], &["uid-report"])).await?;
    let after_delta = lines(&[
        (
            "shop/web-7d9f-abcde/app",
            "Deployment/web",
            "registry.example/shop/web:1.5",
            Some(&rolled),
        ),
        (
            "shop/web-7d9f-abcde/proxy",
            "Deployment/web",
            "registry.example/mesh/proxy:2.0",
            Some(&sidecar),
        ),
        (
            "shop/debug/shell",
            "Pod/debug",
            "registry.example/tools/shell:1",
            Some(&shell),
        ),
    ]);
    eventually("the inventory after the delta", async || {
        let now = server.running(&auditor, &agent.id, None)?.lines();
        Ok((now == after_delta).then_some(()))
    })
    .await?;
    assert_eq!(
        rows_of(&mut sql, "uid-report").await?,
        (0, 1),
        "the gone pod's row ends, and stays"
    );
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "the agent ends its stream: {ended:?}");

    // A new stream starts with a snapshot: rows missing from it end, present rows keep their first sighting.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(std::slice::from_ref(&debug_pod)))
        .await?;
    eventually("the inventory after the second snapshot", async || {
        let now = server.running(&auditor, &agent.id, None)?.rows.len();
        Ok((now == 1).then_some(()))
    })
    .await?;
    assert_eq!(
        rows_of(&mut sql, "uid-web").await?.0,
        0,
        "the web pod's rows end"
    );
    assert_eq!(
        rows_of(&mut sql, "uid-debug").await?,
        (1, 0),
        "one open row, never two"
    );
    let kept: String = query_scalar(
        "SELECT first_seen_at::text FROM agentgw.containers WHERE pod_uid = 'uid-debug'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(kept, debug_seen_at, "a present row keeps first_seen_at");

    // A pod that runs again opens a new row; the ended row keeps its interval.
    stream.send(&delta(&[report_pod], &[])).await?;
    eventually("the report pod running again", async || {
        Ok((rows_of(&mut sql, "uid-report").await? == (1, 1)).then_some(()))
    })
    .await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_unresolved_container_is_kept(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "unresolved", &[]).await?;
    let agent = plane.enrolled("edge").await?;
    let resolved = digest_of("cache");
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream
        .send(&snapshot(&[pod(
            "uid-cache",
            "edge",
            "cache-0",
            ("StatefulSet", "cache"),
            &[
                container("redis", "registry.example/cache/redis:7", Some(&resolved)),
                container("exporter", "registry.example/cache/exporter:latest", None),
            ],
        )]))
        .await?;
    let inventory = eventually("both containers", async || {
        let inventory = plane.server.running(&plane.admin, &agent.id, None)?;
        Ok((inventory.rows.len() >= 2).then_some(inventory))
    })
    .await?;
    assert_eq!(
        inventory.lines(),
        lines(&[
            (
                "edge/cache-0/exporter",
                "StatefulSet/cache",
                "registry.example/cache/exporter:latest",
                None
            ),
            (
                "edge/cache-0/redis",
                "StatefulSet/cache",
                "registry.example/cache/redis:7",
                Some(&resolved)
            ),
        ]),
        "the unresolved container keeps its image reference, without a digest: {:#?}",
        inventory.rows
    );
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");
    Ok(())
}
