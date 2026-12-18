//! Story 3.6 runtime coverage tests (`test-db` step, served binary, rows written by SQL): the posture
//! counts the enrolled clusters by connection and the running fingerprints by match, and a quiet
//! cluster and unmatched fingerprints are gaps with caveats; nothing of it before any agent reports.

use crate::blackbox::{
    Server, TestResult,
    deployment::{DEV, PROD, cluster, fleet, heartbeat, running},
    findings::{get, served},
    posture::{assert_ago, digest},
};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use sqlx::{PgConnection, query};

const PENDING: &str = "00000000-0000-7000-8000-0000000000c3";
const REVOKED: &str = "00000000-0000-7000-8000-0000000000c4";

fn posture(server: &Server, auditor: &str) -> TestResult<Value> {
    get(server, "/api/v1/posture", auditor)
}

/// The gaps of the runtime kinds; the fleet's artifacts also wait their turn.
fn runtime_gaps(answer: &Value) -> Vec<Value> {
    let gaps = answer["gaps"].as_array().into_iter().flatten();
    gaps.filter(|gap| gap["kind"] == "not_reporting" || gap["kind"] == "unmatched")
        .cloned()
        .collect()
}

fn runtime_caveats(answer: &Value) -> Vec<String> {
    let caveats = answer["provenance"]["caveats"]
        .as_array()
        .into_iter()
        .flatten();
    caveats
        .filter_map(Value::as_str)
        .filter(|caveat| caveat.contains("cluster") || caveat.contains("running"))
        .map(str::to_owned)
        .collect()
}

/// A pending cluster, and a revoked one whose open row is no longer running.
async fn pending_and_revoked(sql: &mut PgConnection) -> TestResult {
    query(
        "INSERT INTO agentgw.clusters (id, name, created_by, state, revoked_at) VALUES \
         ($1::uuid, 'pending', 'test', 'pending', NULL), ($2::uuid, 'old', 'test', 'revoked', now())",
    )
    .bind(PENDING)
    .bind(REVOKED)
    .execute(&mut *sql)
    .await?;
    heartbeat(sql, REVOKED).await?;
    let other = digest(77);
    let image = ("registry-a.example/other:1", Some(other.as_str()));
    running(sql, REVOKED, ("shop", "other", "r1"), image, None).await
}

#[sqlx::test(migrations = false)]
async fn the_posture_counts_clusters_and_running_fingerprints(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "posture_runtime_counts").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1, 2]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    cluster(&mut sql, DEV, "dev", true).await?;
    pending_and_revoked(&mut sql).await?;
    let (one, two) = (digest(1), digest(2));
    for (target, pod, digest) in [(PROD, "p1", &one), (PROD, "p2", &one), (DEV, "d1", &two)] {
        let image = ("registry-a.example/app", Some(digest.as_str()));
        running(&mut sql, target, ("shop", "app", pod), image, None).await?;
    }
    // An ended row is no copy.
    let ended = digest(88);
    let image = ("registry-a.example/gone", Some(ended.as_str()));
    running(&mut sql, PROD, ("shop", "gone", "g1"), image, Some(1)).await?;

    let answer = posture(&server, &auditor)?;
    assert_eq!(
        answer["provenance"]["coverage"]["runtime"],
        json!({ "reporting": 2, "stale": 0, "disconnected": 0,
                "running": 2, "matched": 2, "unmatched": 0, "unresolved": 0 })
    );
    assert_eq!(runtime_gaps(&answer), Vec::<Value>::new());
    assert_eq!(runtime_caveats(&answer), Vec::<String>::new());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn before_any_agent_reports_the_posture_has_no_runtime(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "posture_runtime_unreported").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", false).await?;
    let other = digest(50);
    let image = ("docker.io/istio/proxyv2:1.20", Some(other.as_str()));
    running(&mut sql, PROD, ("shop", "app", "p1"), image, None).await?;

    let answer = posture(&server, &auditor)?;
    assert!(
        answer["provenance"]["coverage"].get("runtime").is_none(),
        "{answer}"
    );
    assert_eq!(runtime_gaps(&answer), Vec::<Value>::new());
    assert_eq!(runtime_caveats(&answer), Vec::<String>::new());

    heartbeat(&mut sql, PROD).await?;
    let answer = posture(&server, &auditor)?;
    assert_eq!(answer["provenance"]["coverage"]["runtime"]["reporting"], 1);
    assert_eq!(
        runtime_gaps(&answer),
        [json!({ "kind": "unmatched", "count": 1 })]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_quiet_cluster_and_unmatched_digests_are_gaps_with_caveats(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "posture_runtime_gaps").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    cluster(&mut sql, DEV, "dev", true).await?;
    pending_and_revoked(&mut sql).await?;
    // DEV is silent for 2 h (disconnected after 60 min): its 4 copies still count.
    let one = digest(1);
    for pod in ["d1", "d2", "d3", "d4"] {
        let image = ("registry-a.example/app-01:1", Some(one.as_str()));
        running(&mut sql, DEV, ("payments", "app", pod), image, None).await?;
    }
    query(
        "UPDATE agentgw.heartbeats SET last_heartbeat_at = now() - interval '2 hours' \
         WHERE cluster_id = $1::uuid",
    )
    .bind(DEV)
    .execute(&mut sql)
    .await?;
    // Three unmatched rows of two digests, and one without a digest.
    let (sidecar, mirror) = (digest(50), digest(51));
    let rows = [
        ("s1", Some(sidecar.as_str())),
        ("s2", Some(sidecar.as_str())),
        ("m1", Some(mirror.as_str())),
        ("u1", None),
    ];
    for (pod, digest) in rows {
        let image = ("mirror.example/app:latest", digest);
        running(&mut sql, PROD, ("shop", pod, pod), image, None).await?;
    }

    let answer = posture(&server, &auditor)?;
    assert_eq!(
        answer["provenance"]["coverage"]["runtime"],
        json!({ "reporting": 1, "stale": 0, "disconnected": 1,
                "running": 3, "matched": 1, "unmatched": 2, "unresolved": 1 })
    );
    let mut gaps = runtime_gaps(&answer);
    let since = gaps[0]["since"].take();
    assert_ago(
        Timestamp::now(),
        &since,
        SignedDuration::from_hours(2),
        "since",
    )?;
    assert_eq!(
        gaps,
        [
            json!({ "kind": "not_reporting", "count": 4, "since": null,
                    "cluster": { "cluster_id": DEV, "name": "dev" } }),
            json!({ "kind": "unmatched", "count": 2 })
        ]
    );
    // Runtime gaps follow the artifact gaps and the never-loaded enrichment feeds (Story 4.7).
    let kinds: Vec<&str> = (answer["gaps"].as_array().into_iter().flatten())
        .filter_map(|gap| gap["kind"].as_str())
        .collect();
    let missing = ["feed_missing"; 4];
    let expected = [&["waiting"][..], &missing, &["not_reporting", "unmatched"]].concat();
    assert_eq!(kinds, expected);
    let caveats = runtime_caveats(&answer);
    assert_eq!(caveats.len(), 3, "{caveats:?}");
    let quiet = format!(
        "The cluster dev has not reported since {}",
        since.as_str().unwrap_or("")
    );
    assert!(caveats[0].starts_with(&quiet), "{caveats:?}");
    assert!(caveats[0].ends_with("; its 4 running containers are as of then."));
    assert_eq!(
        caveats[1..],
        [
            "2 running image digests match no image from a connected source.",
            "1 running container has no image digest, so it matches no software."
        ]
    );
    Ok(())
}
