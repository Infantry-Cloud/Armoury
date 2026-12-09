//! Story 3.2 unresolved test (`test-db` step, served binary, gRPC client; AC 2): a container whose
//! runtime gave no digest stays in the running inventory, with its image reference.

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, digest_of, eventually, expected_lines as lines, pod, snapshot},
};
use sqlx::PgPool;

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
