//! Story 3.5 reconciliation tests (`test-db` step, served binary, rows written by SQL): running rows
//! link to the images in scope by digest, never by tag; Software says where each runs and ran, and
//! each running container says whether it matched.

use crate::blackbox::{
    TestResult,
    deployment::{A, B, DAY, DEV, PROD, cluster, detail, fleet, heartbeat, paths, running},
    findings::{get, place, served},
    posture::{artifact, assert_ago, digest},
    software::id,
};
use jiff::{SignedDuration, Timestamp};
use serde_json::json;
use sqlx::query;

#[sqlx::test(migrations = false)]
async fn a_running_digest_links_its_artifacts_and_their_locations(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_links").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1, 3]).await?;
    // One digest under two connections: both artifacts run.
    artifact(&mut sql, 2, B, None, false).await?;
    query("UPDATE inventory.artifacts SET digest = $1, repository = 'mirror' WHERE id = $2::uuid")
        .bind(digest(1))
        .bind(id(2))
        .execute(&mut sql)
        .await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    cluster(&mut sql, DEV, "dev", true).await?;
    let image = ("registry-a.example/app-01:1.0", Some(digest(1)));
    let image = (image.0, image.1.as_deref());
    for (target, pod) in [(PROD, "p1"), (PROD, "p2"), (PROD, "p3"), (DEV, "d1")] {
        let place = ("payments", "payments-api", pod);
        running(&mut sql, target, place, image, None).await?;
    }
    running(&mut sql, PROD, ("old", "legacy", "o1"), image, Some(12)).await?;
    // A disconnected cluster (silent for 2 h) still counts its copies.
    query("UPDATE agentgw.heartbeats SET last_heartbeat_at = now() - interval '2 hours' WHERE cluster_id = $1::uuid")
        .bind(DEV)
        .execute(&mut sql)
        .await?;

    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(
        list["deployment"],
        json!({ "deployed": 2, "not_deployed": 1 })
    );
    let deployed = json!({ "copies": 4, "clusters": 2, "cluster": "dev", "as_of": null });
    // DEV's copy reads as of its last heartbeat (Story 3.6).
    let now = Timestamp::now();
    let quiet = SignedDuration::from_hours(2);
    let without_as_of = |deployment: &serde_json::Value| -> TestResult<serde_json::Value> {
        let mut deployment = deployment.clone();
        assert_ago(
            now,
            &deployment["as_of"].take(),
            quiet,
            "as of DEV's heartbeat",
        )?;
        Ok(deployment)
    };
    for at in [0, 1] {
        assert_eq!(
            without_as_of(&list["items"][at]["deployment"])?,
            deployed,
            "{at}"
        );
    }
    assert_eq!(list["items"][2]["name"], "app-03");
    assert_eq!(
        list["items"][2]["deployment"],
        json!({ "copies": 0, "clusters": 0 })
    );

    let one = detail(&server, 1, &auditor)?;
    assert_eq!(without_as_of(&one["deployment"])?, deployed);
    assert_eq!(
        paths(&one),
        [
            "dev/payments/payments-api 1",
            "prod-eu-west/payments/payments-api 3",
            "prod-eu-west/old/legacy 0 ended"
        ]
    );
    assert_ago(now, &one["locations"][0]["as_of"], quiet, "DEV's location")?;
    let running = &one["locations"][1];
    assert!(running.get("as_of").is_none(), "{running}");
    assert_eq!(running["cluster_id"], PROD);
    assert_eq!(running["workload_kind"], "Deployment");
    let (month, zero) = (SignedDuration::from_secs(30 * DAY), SignedDuration::ZERO);
    assert_ago(now, &running["first_seen_at"], month, "first")?;
    assert_ago(now, &running["last_seen_at"], zero, "the heartbeat")?;
    assert_eq!(paths(&detail(&server, 2, &auditor)?), paths(&one));
    let rows = server.running(&auditor, PROD, None)?.rows;
    assert!(rows.iter().all(|row| row["match"] == "matched"), "{rows:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_tag_never_links_another_digest(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_tag").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    place(&mut sql, 1, "app", &["1.0"]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    let other = digest(99);
    let image = ("registry-a.example/app:1.0", Some(other.as_str()));
    running(&mut sql, PROD, ("shop", "app", "p1"), image, None).await?;

    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(
        list["deployment"],
        json!({ "deployed": 0, "not_deployed": 1 })
    );
    assert_eq!(
        list["items"][0]["deployment"],
        json!({ "copies": 0, "clusters": 0 })
    );
    assert_eq!(detail(&server, 1, &auditor)?["locations"], json!([]));
    let rows = server.running(&auditor, PROD, None)?.rows;
    assert_eq!(rows[0]["match"], "unmatched");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn before_any_agent_reports_software_has_no_deployment(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_unreported").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1, 2]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", false).await?;
    let second = digest(2);
    let image = ("registry-a.example/app-02:1", Some(second.as_str()));
    running(&mut sql, PROD, ("shop", "app", "p1"), image, None).await?;

    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert!(list.get("deployment").is_none(), "{list}");
    assert_eq!(list["items"][0]["name"], "app-01", "not split");
    assert!(list["items"][1].get("deployment").is_none());
    let two = detail(&server, 2, &auditor)?;
    assert!(two.get("deployment").is_none() && two.get("locations").is_none());

    heartbeat(&mut sql, PROD).await?;
    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(list["items"][0]["name"], "app-02", "deployed first");
    assert_eq!(detail(&server, 2, &auditor)?["deployment"]["copies"], 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn each_running_container_says_whether_it_matched(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_match").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    // A removed artifact is out of scope, so its digest matches nothing.
    artifact(&mut sql, 3, A, None, true).await?;
    // Neither does an image whose connection was deleted.
    artifact(&mut sql, 4, B, None, false).await?;
    query("UPDATE inventory.artifacts SET connection_id = NULL WHERE id = $1::uuid")
        .bind(id(4))
        .execute(&mut sql)
        .await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    let (one, three, four, sidecar) = (digest(1), digest(3), digest(4), digest(50));
    let (app, old) = ("registry-a.example/app-01:1", "registry-a.example/app:old");
    let (proxy, latest) = (
        "docker.io/istio/proxyv2:1.20",
        "registry-a.example/app:latest",
    );
    let rows = [
        ("a-matched", app, Some(one.as_str()), "matched"),
        ("b-removed", old, Some(three.as_str()), "unmatched"),
        ("b-xorphaned", old, Some(four.as_str()), "unmatched"),
        ("c-sidecar", proxy, Some(sidecar.as_str()), "unmatched"),
        ("d-unresolved", latest, None, "unresolved"),
    ];
    let mut expected = Vec::new();
    for (pod, image, digest, matched) in rows {
        running(&mut sql, PROD, ("shop", pod, pod), (image, digest), None).await?;
        expected.push(format!("shop/{pod}/app Deployment/{pod} {image} {matched}"));
    }

    // Each row keeps its image reference and location beside its match.
    let shown: Vec<String> = (server.running(&auditor, PROD, None)?.rows.iter())
        .map(|row| {
            let text = |field: &str| row[field].as_str().unwrap_or("<none>").to_owned();
            let place = [text("namespace"), text("pod"), text("container")].join("/");
            let workload = format!("{}/{}", text("workload_kind"), text("workload_name"));
            format!("{place} {workload} {} {}", text("image"), text("match"))
        })
        .collect();
    assert_eq!(shown, expected);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_list_puts_deployed_first_with_fleet_counts_across_pages(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_pages").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, 1..=12).await?;
    // Only an image runs: an OCI artifact with a running digest stays Not deployed.
    artifact(
        &mut sql,
        13,
        A,
        Some("application/vnd.cncf.helm.config.v1+json"),
        false,
    )
    .await?;
    place(&mut sql, 13, "app-13", &[]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    for n in [7, 3, 11, 13] {
        let running_digest = digest(n);
        let image = ("registry-a.example/app", Some(running_digest.as_str()));
        let pod = format!("p{n}");
        running(&mut sql, PROD, ("shop", "app", &pod), image, None).await?;
    }

    let mut names = Vec::new();
    let mut path = "/api/v1/artifacts?limit=2".to_owned();
    loop {
        let page = get(&server, &path, &auditor)?;
        assert_eq!(
            page["deployment"],
            json!({ "deployed": 3, "not_deployed": 10 })
        );
        for item in page["items"].as_array().into_iter().flatten() {
            let name = item["name"].as_str().unwrap_or_default().to_owned();
            if name == "app-13" {
                assert!(item.get("deployment").is_none(), "{item}");
            }
            names.push(name);
        }
        let Some(cursor) = page["page"]["next_cursor"].as_str() else {
            break;
        };
        path = format!("/api/v1/artifacts?limit=2&cursor={cursor}");
    }
    let order = [3, 7, 11, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13];
    let expected: Vec<String> = order.iter().map(|n| format!("app-{n:02}")).collect();
    assert_eq!(names, expected);
    let thirteen = detail(&server, 13, &auditor)?;
    assert!(thirteen.get("deployment").is_none() && thirteen.get("locations").is_none());
    let rows = server.running(&auditor, PROD, None)?.rows;
    let oci = rows.iter().find(|row| row["pod"] == "p13");
    assert_eq!(
        oci.map(|row| row["match"].clone()),
        Some(json!("unmatched"))
    );
    Ok(())
}
