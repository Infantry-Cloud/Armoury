//! Story 3.6 "as of" tests (`test-db` step, served binary, rows written by SQL): a stale or
//! disconnected cluster's copies still count, and read as of its last heartbeat in Software.

use crate::blackbox::{
    TestResult,
    deployment::{DEV, PROD, cluster, detail, fleet, running},
    findings::{get, served},
    posture::{assert_ago, digest},
};
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use sqlx::query;

const EDGE: &str = "00000000-0000-7000-8000-0000000000c5";
const OLD: &str = "00000000-0000-7000-8000-0000000000c6";

/// Sets the last heartbeat of `cluster` to `minutes` ago.
async fn quiet_for(sql: &mut sqlx::PgConnection, cluster: &str, minutes: i32) -> TestResult {
    query(
        "UPDATE agentgw.heartbeats SET last_heartbeat_at = now() - make_interval(mins => $2) \
         WHERE cluster_id = $1::uuid",
    )
    .bind(cluster)
    .bind(minutes)
    .execute(sql)
    .await?;
    Ok(())
}

/// Each location as `cluster copies as_of?`.
fn as_of(detail: &Value) -> Vec<String> {
    let rows = detail["locations"].as_array().into_iter().flatten();
    rows.map(|row| {
        let at = if row["as_of"].is_string() {
            " as_of"
        } else {
            ""
        };
        format!(
            "{} {}{at}",
            row["cluster"].as_str().unwrap_or(""),
            row["copies"]
        )
    })
    .collect()
}

#[sqlx::test(migrations = false)]
async fn a_quiet_clusters_copies_read_as_of_its_last_heartbeat(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "software_as_of").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1, 2]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    cluster(&mut sql, DEV, "dev", true).await?;
    // Enrolled without a heartbeat: disconnected, but with no time to read as of.
    cluster(&mut sql, EDGE, "edge", false).await?;
    let (one, two) = (digest(1), digest(2));
    let rows = [
        (PROD, "p1", &one),
        (DEV, "d1", &one),
        (DEV, "d2", &one),
        (PROD, "p2", &two),
        (EDGE, "e1", &two),
    ];
    for (target, pod, digest) in rows {
        let image = ("registry-a.example/app", Some(digest.as_str()));
        running(&mut sql, target, ("payments", "api", pod), image, None).await?;
    }
    // Stale after 5 min: DEV's last heartbeat 10 min ago.
    quiet_for(&mut sql, DEV, 10).await?;

    let now = Timestamp::now();
    let ten = SignedDuration::from_mins(10);
    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    let first = &list["items"][0]["deployment"];
    assert_eq!(
        (first["copies"].as_i64(), first["clusters"].as_i64()),
        (Some(3), Some(2))
    );
    assert_ago(now, &first["as_of"], ten, "app-01 as of DEV's heartbeat")?;
    let second = &list["items"][1]["deployment"];
    assert_eq!(second["copies"], 2, "still deployed");
    assert!(second.get("as_of").is_none(), "{second}");

    let one = detail(&server, 1, &auditor)?;
    assert_ago(now, &one["deployment"]["as_of"], ten, "the detail")?;
    assert_eq!(as_of(&one), ["dev 2 as_of", "prod-eu-west 1"]);
    assert_ago(now, &one["locations"][0]["as_of"], ten, "the location")?;
    assert_eq!(
        as_of(&detail(&server, 2, &auditor)?),
        ["edge 1", "prod-eu-west 1"]
    );

    // Reporting again: nothing reads as of.
    quiet_for(&mut sql, DEV, 0).await?;
    let one = detail(&server, 1, &auditor)?;
    assert!(one["deployment"].get("as_of").is_none(), "{one}");
    assert_eq!(as_of(&one), ["dev 2", "prod-eu-west 1"]);

    // Two quiet clusters run one digest: it reads as of the earlier heartbeat.
    cluster(&mut sql, OLD, "old", true).await?;
    let image = ("registry-a.example/app", Some(digest(1)));
    let image = (image.0, image.1.as_deref());
    running(&mut sql, OLD, ("payments", "api", "o1"), image, None).await?;
    quiet_for(&mut sql, DEV, 10).await?;
    quiet_for(&mut sql, OLD, 120).await?;
    let now = Timestamp::now();
    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    let two_hours = SignedDuration::from_hours(2);
    assert_ago(
        now,
        &list["items"][0]["deployment"]["as_of"],
        two_hours,
        "the earliest",
    )?;
    let one = detail(&server, 1, &auditor)?;
    assert_eq!(
        as_of(&one),
        ["dev 2 as_of", "old 1 as_of", "prod-eu-west 1"]
    );
    assert_ago(
        now,
        &one["locations"][1]["as_of"],
        two_hours,
        "OLD's location",
    )?;
    Ok(())
}
