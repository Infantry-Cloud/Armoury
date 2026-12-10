//! Story 3.5 history tests (`test-db` step, served binary): an artifact that stopped running keeps its
//! past locations with their end times; a revocation ends copies, also after the cluster enrols again.

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    deployment::{DAY, DEV, PROD, cluster, detail, fleet, heartbeat, paths, running},
    findings::{get, served},
    posture::{assert_ago, digest},
};
use jiff::{SignedDuration, Timestamp};
use serde_json::json;
use sqlx::query;

#[sqlx::test(migrations = false)]
async fn a_stopped_artifact_keeps_its_past_locations_with_end_times(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_stopped").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    let first = digest(1);
    let image = ("registry-a.example/app-01:1", Some(first.as_str()));
    running(&mut sql, PROD, ("payments", "api", "p1"), image, Some(20)).await?;
    running(&mut sql, PROD, ("payments", "api", "p2"), image, Some(12)).await?;
    running(&mut sql, PROD, ("batch", "report", "b1"), image, Some(15)).await?;

    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(
        list["deployment"],
        json!({ "deployed": 0, "not_deployed": 1 })
    );
    let now = Timestamp::now();
    let twelve_days = SignedDuration::from_secs(12 * DAY);
    let deployment = &list["items"][0]["deployment"];
    assert_eq!(
        (deployment["copies"].clone(), deployment["clusters"].clone()),
        (json!(0), json!(0))
    );
    assert_ago(
        now,
        &deployment["last_deployed_at"],
        twelve_days,
        "last deployed",
    )?;

    let one = detail(&server, 1, &auditor)?;
    assert_eq!(
        paths(&one),
        [
            "prod-eu-west/payments/api 0 ended",
            "prod-eu-west/batch/report 0 ended"
        ],
        "by the latest end"
    );
    let past = &one["locations"][0];
    assert_eq!(past["ended_at"], past["last_seen_at"]);
    assert_ago(now, &past["ended_at"], twelve_days, "ended")?;
    assert_ago(
        now,
        &past["first_seen_at"],
        SignedDuration::from_secs(30 * DAY),
        "first",
    )?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revoked_cluster_ends_its_copies_at_revocation(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_revoked").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", true).await?;
    let first = digest(1);
    let image = ("registry-a.example/app-01:1", Some(first.as_str()));
    running(&mut sql, PROD, ("payments", "api", "p1"), image, None).await?;
    query(
        "UPDATE agentgw.clusters SET state = 'revoked', revoked_at = now() - interval '3 days' \
         WHERE id = $1::uuid",
    )
    .bind(PROD)
    .execute(&mut sql)
    .await?;

    let three_days = SignedDuration::from_secs(3 * DAY);
    let now = Timestamp::now();
    let deployment = detail(&server, 1, &auditor)?["deployment"].clone();
    assert_eq!(deployment["copies"], 0, "{deployment}");
    assert_ago(now, &deployment["last_deployed_at"], three_days, "revoked")?;
    let one = detail(&server, 1, &auditor)?;
    assert_eq!(paths(&one), ["prod-eu-west/payments/api 0 ended"]);
    assert_ago(
        now,
        &one["locations"][0]["ended_at"],
        three_days,
        "ended at revocation",
    )?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revocation_still_ends_the_copies_after_the_cluster_enrols_again(
    superuser: sqlx::PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "deployment_reenrolled", &[]).await?;
    let (server, admin) = (&plane.server, plane.admin.as_str());
    let auditor = plane.store.session_for("auditor").await?;
    let agent = plane.enrolled("prod-eu-west").await?;
    let mut sql = plane.store.sql().await?;
    fleet(&mut sql, [1]).await?;
    let first = digest(1);
    let image = ("registry-a.example/app-01:1", Some(first.as_str()));
    running(&mut sql, &agent.id, ("payments", "api", "p1"), image, None).await?;
    heartbeat(&mut sql, &agent.id).await?;
    let response = server.revoke_cluster(admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    query("UPDATE agentgw.clusters SET revoked_at = now() - interval '3 days' WHERE id = $1::uuid")
        .bind(&agent.id)
        .execute(&mut sql)
        .await?;

    // Before its first snapshot, the enrolled-again cluster runs nothing it ran before the revocation.
    plane.enrol(&server.new_token(admin, &agent.id)?).await?;
    let one = detail(server, 1, &auditor)?;
    assert_eq!(one["deployment"]["copies"], 0, "{one}");
    assert_eq!(paths(&one), ["prod-eu-west/payments/api 0 ended"]);
    let three_days = SignedDuration::from_secs(3 * DAY);
    let ended = &one["locations"][0]["ended_at"];
    assert_ago(
        Timestamp::now(),
        ended,
        three_days,
        "ended at the revocation",
    )?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_running_location_before_its_first_heartbeat_was_last_seen_at_its_newest_copy(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "deployment_unheard").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, [1]).await?;
    cluster(&mut sql, PROD, "prod-eu-west", false).await?;
    cluster(&mut sql, DEV, "dev", true).await?;
    let first = digest(1);
    let image = ("registry-a.example/app-01:1", Some(first.as_str()));
    running(&mut sql, PROD, ("payments", "api", "p1"), image, None).await?;
    running(&mut sql, PROD, ("payments", "api", "p2"), image, None).await?;
    query(
        "UPDATE agentgw.containers SET first_seen_at = now() - interval '2 days' WHERE pod = 'p2'",
    )
    .execute(&mut sql)
    .await?;

    let one = detail(&server, 1, &auditor)?;
    assert_eq!(paths(&one), ["prod-eu-west/payments/api 2"]);
    let location = &one["locations"][0];
    let now = Timestamp::now();
    assert_ago(
        now,
        &location["last_seen_at"],
        SignedDuration::from_secs(2 * DAY),
        "newest copy",
    )?;
    assert_ago(
        now,
        &location["first_seen_at"],
        SignedDuration::from_secs(30 * DAY),
        "first",
    )?;
    let list = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(
        list["items"][0]["deployment"],
        json!({ "copies": 2, "clusters": 1, "cluster": "prod-eu-west" })
    );
    Ok(())
}
