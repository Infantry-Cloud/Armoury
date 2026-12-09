//! Story 3.2 report tests (`test-db` step, served binary, gRPC client; AC 2, AC 3): snapshots and deltas
//! keep the running inventory of the certificate's cluster, and of no other cluster.

use std::collections::BTreeSet;

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, delta, digest_of, eventually, expected_lines as lines, pod, snapshot},
};
use sqlx::{PgConnection, PgPool, query_as, query_scalar};

/// The pod UID of the bystander cluster, which a delta of the other cluster also names.
const BYSTANDER_POD: &str = "uid-bystander";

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

#[sqlx::test(migrations = false)]
async fn a_snapshot_and_deltas_update_the_running_inventory(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "inventory", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("prod-eu-west").await?;
    let bystander = plane.enrolled("prod-us-east").await?;
    let auditor = plane.store.session_for("auditor").await?;
    let (web, sidecar, report, rolled) = (
        digest_of("web"),
        digest_of("sidecar"),
        digest_of("report"),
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
        // Unresolved, so each snapshot reports a row whose digest is NULL in both places.
        &[container("shell", "registry.example/tools/shell:1", None)],
    );

    // The bystander cluster reports one pod first: no report of `agent` may change its row.
    let other = plane
        .port
        .open_reports(&bystander.trust, bystander.identity())?;
    let own = [container("app", "registry.example/own/app:1", None)];
    other
        .send(&snapshot(&[pod(
            BYSTANDER_POD,
            "shop",
            "own",
            ("Pod", "own"),
            &own,
        )]))
        .await?;
    assert!(other.finish().await?.is_ok(), "the bystander's stream");
    let untouched = server.running(admin, &bystander.id, None)?.lines();
    assert_eq!(untouched.len(), 1, "the bystander's own row");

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
            None,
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
        server.running(admin, &bystander.id, None)?.lines(),
        untouched,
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
    let (debug_seen_at, debug_seen_us): (String, i64) = query_as(
        "SELECT first_seen_at::text, floor(extract(epoch FROM first_seen_at) * 1000000)::bigint \
         FROM agentgw.containers WHERE pod_uid = 'uid-debug'",
    )
    .fetch_one(&mut sql)
    .await?;
    let shown = seen.rows.iter().find(|row| row["pod"] == "debug");
    let shown = shown.and_then(|row| row["first_seen_at"].as_str());
    let shown: jiff::Timestamp = shown.ok_or("no first_seen_at")?.parse()?;
    assert_eq!(shown.as_microsecond(), debug_seen_us, "as stored");

    // A delta replaces a changed pod's rows and ends the rows of a pod that is gone. `app` keeps
    // its image on a new digest, `proxy` keeps its digest under a new image: each is a change.
    let changed = pod(
        "uid-web",
        "shop",
        "web-7d9f-abcde",
        ("Deployment", "web"),
        &[
            container("app", "registry.example/shop/web:1.4", Some(&rolled)),
            container("proxy", "registry.example/mesh/proxy:2.1", Some(&sidecar)),
        ],
    );
    // The delta also names the bystander's pod UID: a UID is a pod of the certificate's cluster only.
    let removed = ["uid-report", BYSTANDER_POD];
    stream.send(&delta(&[changed], &removed)).await?;
    let after_delta = lines(&[
        (
            "shop/web-7d9f-abcde/app",
            "Deployment/web",
            "registry.example/shop/web:1.4",
            Some(&rolled),
        ),
        (
            "shop/web-7d9f-abcde/proxy",
            "Deployment/web",
            "registry.example/mesh/proxy:2.1",
            Some(&sidecar),
        ),
        (
            "shop/debug/shell",
            "Pod/debug",
            "registry.example/tools/shell:1",
            None,
        ),
    ]);
    eventually("the inventory after the delta", async || {
        let now = server.running(&auditor, &agent.id, None)?.lines();
        Ok((now == after_delta).then_some(()))
    })
    .await?;
    assert_eq!(
        rows_of(&mut sql, "uid-web").await?,
        (2, 2),
        "a new digest alone and a new image alone each end the old row"
    );
    assert_eq!(
        rows_of(&mut sql, "uid-report").await?,
        (0, 1),
        "the gone pod's row ends, and stays"
    );
    assert_eq!(
        server.running(admin, &bystander.id, None)?.lines(),
        untouched,
        "a removed pod UID ends no row of another cluster"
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
        rows_of(&mut sql, "uid-web").await?,
        (0, 4),
        "the web pod's rows end, and every ended row stays"
    );
    assert_eq!(
        rows_of(&mut sql, "uid-debug").await?,
        (1, 0),
        "the unresolved row stays open, never ended and opened again"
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

    // Running rows are never deleted: the application login has no right that removes one.
    let mut app = plane.store.database.application().await?;
    for privilege in ["DELETE", "TRUNCATE"] {
        let held: bool = query_scalar("SELECT has_table_privilege('agentgw.containers', $1)")
            .bind(privilege)
            .fetch_one(&mut app)
            .await?;
        assert!(
            !held,
            "the application login has {privilege} on agentgw.containers"
        );
    }
    Ok(())
}
