//! Story 2.10 trend test (`test-db` step, served binary): the posture's open-issue trend counts
//! issues from the findings and their history on the artifacts in scope at each point.

mod blackbox;

use blackbox::{
    TestResult,
    evidence::set_clock,
    findings::{Finding, checked, finding, get, grype_db, resolve, served},
    posture::{connection, digest, timestamp},
};
use jiff::SignedDuration;
use serde_json::json;
use sqlx::{PgPool, query, query_scalar};

const A: &str = "00000000-0000-7000-8000-00000000000a";

#[sqlx::test(migrations = false)]
async fn the_trend_counts_issues_from_history(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "trend").await?;
    let mut sql = store.sql().await?;
    let empty = get(&server, "/api/v1/posture", &auditor)?;
    assert_eq!(
        empty["issues_trend"],
        json!([]),
        "no point before a finding"
    );

    // The superuser's test clock writes each version at its time; partitions from 41 days back.
    let base: String = query_scalar("SELECT now()::text")
        .fetch_one(&mut sql)
        .await?;
    set_clock(&mut sql, &base, "-41 days").await?;
    query("SELECT evidence.ensure_partitions(3)")
        .execute(&mut sql)
        .await?;
    let db = grype_db(&mut sql).await?;
    connection(&mut sql, A, "https://registry-a.example", "status = 'ok'").await?;
    checked(&mut sql, &db, &[(1, A, false), (2, A, false)]).await?;
    let issue = |id| Finding::new(id, "high");
    set_clock(&mut sql, &base, "-40 days").await?;
    finding(&mut sql, 1, &issue("CVE-OLD")).await?;
    set_clock(&mut sql, &base, "-2 days -1 hour").await?;
    finding(&mut sql, 1, &issue("CVE-X")).await?;
    finding(&mut sql, 1, &issue("CVE-Y")).await?;
    set_clock(&mut sql, &base, "-1 day -1 hour").await?;
    resolve(&mut sql, 1, "CVE-Y").await?;
    finding(&mut sql, 2, &issue("CVE-Z")).await?;
    finding(&mut sql, 2, &issue("CVE-X")).await?;
    finding(&mut sql, 1, &issue("CVE-V")).await?;
    set_clock(&mut sql, &base, "-1 hour").await?;
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE repository = 'app' AND digest = $1")
        .bind(digest(2))
        .execute(&mut sql)
        .await?;
    query("SELECT set_config('armoury.clock', '', false)")
        .execute(&mut sql)
        .await?;

    let answer = get(&server, "/api/v1/posture", &auditor)?;
    let as_of = timestamp(&answer["as_of"])?;
    let points: Vec<(SignedDuration, u64)> = answer["issues_trend"]
        .as_array()
        .ok_or("no trend")?
        .iter()
        .map(|point| {
            let at = timestamp(&point["at"]).map_err(|error| error.to_string())?;
            Ok((
                as_of.duration_since(at),
                point["open"].as_u64().unwrap_or(u64::MAX),
            ))
        })
        .collect::<Result<_, String>>()?;
    let day = SignedDuration::from_hours(24);
    // OLD throughout. Two days back: X and Y. One day back: X twice, Z and V. Now: Z's artifact is gone.
    let mut expected: Vec<(SignedDuration, u64)> = (3..=30).rev().map(|k| (day * k, 1)).collect();
    expected.extend([(day * 2, 3), (day, 4), (SignedDuration::ZERO, 3)]);
    assert_eq!(points, expected, "30 days back, older findings included");
    let findings = get(&server, "/api/v1/findings", &auditor)?;
    assert_eq!(
        findings["page"]["counts"]["open"], 3,
        "the last point is the open count"
    );
    Ok(())
}
