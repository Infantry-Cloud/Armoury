//! Story 3.5 helpers: connections and artifacts, clusters, heartbeats and running rows written by
//! SQL for the reconciliation tests, and an artifact's locations in short form.

use serde_json::Value;
use sqlx::{PgConnection, query};

use super::{
    Server, TestResult,
    findings::{get, place},
    posture::{artifact, connection},
    software::id,
};

pub const A: &str = "00000000-0000-7000-8000-00000000000a";
pub const B: &str = "00000000-0000-7000-8000-00000000000b";
pub const PROD: &str = "00000000-0000-7000-8000-0000000000c1";
pub const DEV: &str = "00000000-0000-7000-8000-0000000000c2";
pub const DAY: i64 = 24 * 60 * 60;

/// Connections A and B, and the artifacts `n` on A, each `app-NN`.
pub async fn fleet(sql: &mut PgConnection, artifacts: impl IntoIterator<Item = u32>) -> TestResult {
    let ok = "status = 'ok', last_success_at = now() - interval '3 minutes'";
    connection(sql, A, "https://registry-a.example", ok).await?;
    connection(sql, B, "https://registry-b.example", ok).await?;
    for n in artifacts {
        artifact(sql, n, A, None, false).await?;
        place(sql, n, &format!("app-{n:02}"), &[]).await?;
    }
    Ok(())
}

/// An enrolled cluster, with a heartbeat now when `reported`.
pub async fn cluster(sql: &mut PgConnection, id: &str, name: &str, reported: bool) -> TestResult {
    query(
        "INSERT INTO agentgw.clusters (id, name, created_by, state) \
         VALUES ($1::uuid, $2, 'test', 'enrolled')",
    )
    .bind(id)
    .bind(name)
    .execute(&mut *sql)
    .await?;
    if reported {
        heartbeat(sql, id).await?;
    }
    Ok(())
}

pub async fn heartbeat(sql: &mut PgConnection, cluster: &str) -> TestResult {
    query(
        "INSERT INTO agentgw.heartbeats (cluster_id, last_heartbeat_at, transport) \
         VALUES ($1::uuid, now(), 'grpc')",
    )
    .bind(cluster)
    .execute(sql)
    .await?;
    Ok(())
}

/// One container of `pod` in `namespace/workload` (a Deployment), first seen 30 days ago; ended
/// `ended_days` ago, else open.
pub async fn running(
    sql: &mut PgConnection,
    cluster: &str,
    (namespace, workload, pod): (&str, &str, &str),
    (image, digest): (&str, Option<&str>),
    ended_days: Option<i32>,
) -> TestResult {
    query(
        "INSERT INTO agentgw.containers (cluster_id, pod_uid, namespace, workload_kind, \
         workload_name, pod, container, image, digest, unresolved, first_seen_at, ended_at) \
         VALUES ($1::uuid, $2, $3, 'Deployment', $4, $2, 'app', $5, $6, $6 IS NULL, \
         now() - interval '30 days', now() - make_interval(days => $7))",
    )
    .bind(cluster)
    .bind(pod)
    .bind(namespace)
    .bind(workload)
    .bind(image)
    .bind(digest)
    .bind(ended_days)
    .execute(sql)
    .await?;
    Ok(())
}

pub fn detail(server: &Server, n: u32, auditor: &str) -> TestResult<Value> {
    get(server, &format!("/api/v1/artifacts/{}", id(n)), auditor)
}

/// Each location as `cluster/namespace/workload copies ended?`.
pub fn paths(detail: &Value) -> Vec<String> {
    let rows = detail["locations"].as_array().into_iter().flatten();
    rows.map(|row| {
        let text = |field: &str| row[field].as_str().unwrap_or("<none>").to_owned();
        let ended = if row["ended_at"].is_string() {
            " ended"
        } else {
            ""
        };
        let path = [text("cluster"), text("namespace"), text("workload_name")].join("/");
        format!("{path} {}{ended}", row["copies"])
    })
    .collect()
}
