//! Story 3.2 validity tests (`test-db` step, served binary, gRPC client; AC 2): a report that breaks a
//! rule of the protocol or of a stored text ends its stream with its own status and changes no row.

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    running::{container, delta, digest_of, heartbeat, pod, snapshot},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_scalar};

const INVALID_ARGUMENT: u32 = 3;
const FAILED_PRECONDITION: u32 = 9;
const IMAGE: &str = "registry.example/shop/web:1";

/// Every row of the table as text, open or ended: equal dumps mean that nothing was written.
async fn stored(sql: &mut PgConnection) -> TestResult<String> {
    let dump: Option<String> = query_scalar(
        "SELECT string_agg(c::text, E'\n' ORDER BY c.id) FROM agentgw.containers AS c",
    )
    .fetch_one(sql)
    .await?;
    Ok(dump.unwrap_or_default())
}

/// A pod `bad` of the namespace `shop` with one container.
fn one(uid: &str, namespace: &str, name: &str, image: &str) -> Value {
    let containers = [container(name, image, None)];
    pod(uid, namespace, "bad", ("Pod", "bad"), &containers)
}

#[sqlx::test(migrations = false)]
async fn an_invalid_report_ends_its_stream_and_changes_no_row(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "validity", &[]).await?;
    let agent = plane.enrolled("edge").await?;
    let mut sql = plane.store.sql().await?;
    let kept = [container("app", IMAGE, Some(&digest_of("kept")))];
    let valid = snapshot(&[pod("uid-kept", "shop", "kept", ("Pod", "kept"), &kept)]);

    // The control: the valid snapshot alone is stored, and its stream ends well.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&valid).await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "the control stream: {ended:?}");
    let before = stored(&mut sql).await?;
    assert_eq!(before.lines().count(), 1, "the control row: {before}");

    let long = "n".repeat(254);
    let long_image = "i".repeat(4097);
    // Each report follows `opening` on a new stream; a valid delta proves that only its place refuses it.
    let rolled = delta(&[one("uid-new", "shop", "main", IMAGE)], &["uid-kept"]);
    let cases = [
        ("no kind", Some(&valid), json!({}), INVALID_ARGUMENT),
        (
            "a pod without a UID",
            Some(&valid),
            snapshot(&[one("", "shop", "main", IMAGE)]),
            INVALID_ARGUMENT,
        ),
        (
            "NUL in the UID of a pod without containers",
            Some(&valid),
            snapshot(&[pod("uid\0", "shop", "bad", ("Pod", "bad"), &[])]),
            INVALID_ARGUMENT,
        ),
        (
            "NUL in a container name",
            Some(&valid),
            delta(&[one("uid-bad", "shop", "ma\0in", IMAGE)], &[]),
            INVALID_ARGUMENT,
        ),
        (
            "NUL in a removed pod UID",
            Some(&valid),
            delta(&[], &["uid-kept", "uid\0"]),
            INVALID_ARGUMENT,
        ),
        (
            "a namespace of 254 bytes",
            Some(&valid),
            snapshot(&[one("uid-bad", &long, "main", IMAGE)]),
            INVALID_ARGUMENT,
        ),
        (
            "an image of 4097 bytes",
            Some(&valid),
            delta(&[one("uid-bad", "shop", "main", &long_image)], &[]),
            INVALID_ARGUMENT,
        ),
        (
            "a removed pod UID of 254 bytes",
            Some(&valid),
            delta(&[], &["uid-kept", &long]),
            INVALID_ARGUMENT,
        ),
        (
            "a delta as the first report",
            None,
            rolled.clone(),
            FAILED_PRECONDITION,
        ),
        (
            "a delta after a heartbeat only",
            Some(&heartbeat()),
            rolled.clone(),
            FAILED_PRECONDITION,
        ),
    ];
    for (what, opening, report, code) in cases {
        let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
        if let Some(opening) = opening {
            stream.send(opening).await?;
        }
        stream.send(&report).await?;
        let ended = stream.ended().await?;
        assert!(ended.is_status(code), "{what}: {ended:?}");
        assert_eq!(stored(&mut sql).await?, before, "{what}: the stored rows");
    }

    // The same delta after its snapshot is stored: the stream above refused it for its place alone.
    let stream = plane.port.open_reports(&agent.trust, agent.identity())?;
    stream.send(&valid).await?;
    stream.send(&rolled).await?;
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "a delta after its snapshot: {ended:?}");
    assert_ne!(stored(&mut sql).await?, before, "the delta is stored");
    Ok(())
}
