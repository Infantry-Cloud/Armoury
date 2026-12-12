//! Story 4.3 issue tests (`test-db` step, served binary, a KEV and EPSS stub, rows written by SQL): a
//! new snapshot re-joins issues on any alias of any place with no scan or finding write, each datum
//! with its source and retrieval time; a KEV-listed issue below critical needs attention (DW-113 G14)
//! and comes first among its severity. Its helpers serve `enrichment_record_issues` too.

use std::time::Duration;

use crate::blackbox::{
    Server, TestResult, becomes_true,
    database::Store,
    enrichment_stub::EnrichmentStub,
    findings::{Finding, checked, finding, get, grype_db},
    onboarding::reenumerated_at_start,
    posture::{connection, timestamp},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar};

const WITHIN: Duration = Duration::from_secs(60);
const A: &str = "00000000-0000-7000-8000-00000000000a";
pub(crate) const GHSA: &str = "GHSA-hrxh-6v49-42gf";
pub(crate) const CVE: &str = "CVE-2026-0042";
pub(crate) const VECTOR: &str = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H";
/// A second CVE alias, on place 1 only; it sorts before `CVE`.
const SECOND: &str = "CVE-2025-0001";
/// An issue no KEV lists; it sorts before `GHSA`.
const UNLISTED: &str = "CVE-2020-0001";

/// A served control plane that checks the stub every second; with an auditor session.
pub(crate) async fn served(
    superuser: &PgPool,
    label: &str,
    stub: &EnrichmentStub,
) -> TestResult<(Store, Server, String)> {
    let mut store = Store::create(superuser, label).await?;
    let env = &mut store.settings.serve_env;
    env.extend(stub.env());
    env.push(("ARMOURY_ENRICHMENT_UPDATE_INTERVAL", Some("1s".to_owned())));
    env.push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    assert!(
        reenumerated_at_start(&mut store.sql().await?).await?,
        "{}",
        server.log()
    );
    let auditor = store.session_for("auditor").await?;
    Ok((store, server, auditor))
}

/// Artifacts 1 and 2 on A, each with `GHSA` on the same package version: only 2's record names
/// `CVE` as an alias, and only 1 (the representative place, scanned last) has CVSS.
pub(crate) async fn fleet(sql: &mut PgConnection, severity: &str) -> TestResult<String> {
    let db = grype_db(sql).await?;
    connection(
        sql,
        A,
        "https://registry-a.example",
        "status = 'ok', last_success_at = now()",
    )
    .await?;
    checked(sql, &db, &[(1, A, false), (2, A, false)]).await?;
    for n in [1, 2] {
        finding(sql, n, &Finding::new(GHSA, severity)).await?;
    }
    query(
        "UPDATE scan.findings SET aliases = ARRAY[$1, $2] \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000002'",
    )
    .bind(CVE)
    .bind(GHSA)
    .execute(&mut *sql)
    .await?;
    query(
        "UPDATE scan.findings SET cvss = jsonb_build_array(jsonb_build_object('record', $1::text, \
         'version', '3.1', 'vector', $2::text, 'base_score', 9.8)) \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000001'",
    )
    .bind(GHSA)
    .bind(VECTOR)
    .execute(&mut *sql)
    .await?;
    query(
        "UPDATE scan.scans SET evaluated_at = now() - interval '1 hour' \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000002'",
    )
    .execute(&mut *sql)
    .await?;
    Ok(db)
}

pub(crate) fn issue(server: &Server, session: &str) -> TestResult<Value> {
    let list = get(server, "/api/v1/findings", session)?;
    Ok(list["items"][0].clone())
}

async fn snapshot_count(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM enrichment.snapshots")
        .fetch_one(sql)
        .await?)
}

/// What a re-match would change: finding history versions, scan jobs and evaluation times.
async fn untouched(sql: &mut PgConnection) -> TestResult<(i64, i64, Vec<String>)> {
    let history: i64 = query_scalar("SELECT count(*) FROM scan.findings_history")
        .fetch_one(&mut *sql)
        .await?;
    let jobs: i64 =
        query_scalar("SELECT count(*) FROM river.river_job WHERE kind = 'scan.artifact'")
            .fetch_one(&mut *sql)
            .await?;
    let evaluated: Vec<String> =
        query_scalar("SELECT evaluated_at::text FROM scan.scans ORDER BY artifact_id")
            .fetch_all(&mut *sql)
            .await?;
    Ok((history, jobs, evaluated))
}

#[sqlx::test(migrations = false)]
async fn a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    stub.publish_kev(
        "2026.12.10",
        "2026-12-10T20:00:00Z",
        &[("CVE-2021-44228", "2021-12-10")],
    );
    stub.publish_epss("2026-12-10", &[("CVE-2021-44228", "0.94358")]);
    let (store, server, auditor) = served(&superuser, "enrichrejoin", &stub).await?;
    let mut sql = store.sql().await?;
    let db = fleet(&mut sql, "high").await?;
    query(
        "UPDATE scan.findings SET aliases = ARRAY[$1, $2] \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000001'",
    )
    .bind(SECOND)
    .bind(GHSA)
    .execute(&mut sql)
    .await?;
    let started = std::time::Instant::now();
    while snapshot_count(&mut sql).await? < 2 && started.elapsed() < WITHIN {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert_eq!(snapshot_count(&mut sql).await?, 2, "{}", server.log());
    let before = issue(&server, &auditor)?;
    assert_eq!(
        (before["kev"].clone(), before["needs_attention"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(
        before["details"]["aliases"],
        json!([SECOND, CVE, GHSA]),
        "every place's aliases"
    );
    assert!(before["details"].get("kev").is_none() && before["details"].get("epss").is_none());
    let was = untouched(&mut sql).await?;

    // Two aliases listed and scored: the earliest dateAdded and the highest value are shown.
    stub.publish_kev(
        "2026.12.11",
        "2026-12-11T20:00:00Z",
        &[(SECOND, "2026-12-05"), (CVE, "2026-12-01")],
    );
    stub.publish_epss(
        "2026-12-11",
        &[(SECOND, "0.3"), (CVE, "0.5"), ("CVE-2021-44228", "0.9")],
    );
    let joined = becomes_true(WITHIN, || {
        let details = &issue(&server, &auditor)?["details"];
        Ok(details["kev"]["version"] == "2026.12.11" && details["epss"]["version"] == "2026-12-11")
    })?;
    assert!(joined, "{}", server.log());
    let after = issue(&server, &auditor)?;
    assert_eq!(after["kev"], true, "the KEV lists an alias of one place");
    assert_eq!(after["needs_attention"], true);
    let details = &after["details"];
    let retrieved: i64 = query_scalar(
        "SELECT floor(extract(epoch FROM retrieved_at) * 1000000)::bigint \
         FROM enrichment.snapshots WHERE source = 'kev' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(details["kev"]["added"], "2026-12-01");
    assert_eq!(
        timestamp(&details["kev"]["retrieved_at"])?.as_microsecond(),
        retrieved
    );
    assert_eq!(details["epss"]["value"], 0.5);
    assert_eq!(
        details["epss"]["vulnerability_id"], CVE,
        "the alias the score is for"
    );
    assert!(details["epss"]["retrieved_at"].is_string());
    // CVSS is the Grype record's, as of the Grype DB that gave it.
    let activated: i64 = query_scalar(
        "SELECT floor(extract(epoch FROM activated_at) * 1000000)::bigint \
         FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(&db)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        timestamp(&details["cvss"][0]["retrieved_at"])?.as_microsecond(),
        activated
    );
    let mut cvss = details["cvss"].clone();
    cvss[0]["retrieved_at"] = Value::Null;
    assert_eq!(
        cvss,
        json!([{ "record": GHSA, "version": "3.1", "vector": VECTOR, "base_score": 9.8,
            "retrieved_at": null }]),
        "no source when the record names nobody"
    );
    assert_eq!(
        untouched(&mut sql).await?,
        was,
        "no re-match, scan job or finding write"
    );
    assert_eq!(snapshot_count(&mut sql).await?, 4);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_kev_listed_issue_below_critical_needs_attention(superuser: PgPool) -> TestResult {
    let stub = EnrichmentStub::start()?;
    stub.publish_kev("2026.12.10", "2026-12-10T20:00:00Z", &[(CVE, "2026-12-01")]);
    stub.publish_epss("2026-12-10", &[(CVE, "0.01")]);
    let (store, server, auditor) = served(&superuser, "enrichattention", &stub).await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, "medium").await?;
    // The same severity and places, and first by ID: only the KEV puts the listed issue first.
    for n in [1, 2] {
        finding(&mut sql, n, &Finding::new(UNLISTED, "medium")).await?;
    }
    query("UPDATE scan.findings SET cvss = NULL")
        .execute(&mut sql)
        .await?;
    let listed = becomes_true(WITHIN, || Ok(issue(&server, &auditor)?["kev"] == true))?;
    assert!(listed, "{}", server.log());
    let first = get(&server, "/api/v1/findings?limit=1", &auditor)?;
    assert_eq!(first["items"][0]["vulnerability_id"], GHSA, "{first}");
    assert_eq!(
        first["page"]["counts"]["exploited"], 0,
        "listed, but not critical"
    );
    let cursor = first["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let path = format!("/api/v1/findings?limit=1&cursor={cursor}");
    let second = get(&server, &path, &auditor)?;
    let next = &second["items"][0];
    assert_eq!(
        (&next["vulnerability_id"], &next["kev"]),
        (&json!(UNLISTED), &json!(false)),
        "{second}"
    );
    let list = get(&server, "/api/v1/findings?needs_attention=true", &auditor)?;
    assert_eq!(list["page"]["total"], 1, "{list}");
    assert_eq!(list["items"][0]["group"], "medium");
    assert_eq!(list["items"][0]["needs_attention"], true);
    assert_eq!(list["page"]["counts"]["needs_attention"], 1);
    // Scanned before Story 4.3: no CVSS recorded, so the details have none.
    assert!(list["items"][0]["details"].get("cvss").is_none(), "{list}");
    assert_eq!(snapshot_count(&mut sql).await?, 2);

    query("UPDATE scan.findings SET severity = 'critical' WHERE vulnerability_id = $1")
        .bind(GHSA)
        .execute(&mut sql)
        .await?;
    let list = get(&server, "/api/v1/findings", &auditor)?;
    assert_eq!(list["page"]["counts"]["exploited"], 1, "{list}");
    Ok(())
}
