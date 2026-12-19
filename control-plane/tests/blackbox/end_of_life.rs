//! Story 4.9 helpers: the end-of-life documents of the tests, a checked artifact with packages of each
//! kind, the snapshot count and the packages and freshness entry that the Software answers give.

use std::time::{Duration, Instant};

use serde_json::Value;
use sqlx::{PgConnection, query, query_as, query_scalar};

use super::{
    Server, TestResult,
    enrichment_stub::Product,
    findings::{checked, get, grype_db},
    posture::{artifact, connection},
    software::{id, packages},
};

const WITHIN: Duration = Duration::from_secs(60);
const A: &str = "00000000-0000-7000-8000-00000000000a";
pub const FIRST: &str = "2026-12-12T00:07:21+00:00";
pub const FIRST_VERSION: &str = "2026-12-12T00:07:21Z";
pub const NEWER: &str = "2026-12-14T00:07:21+00:00";
pub const NEWER_VERSION: &str = "2026-12-14T00:07:21Z";

/// django 3.2 past since 2024-04-01, 5.2 until 2031-10-31; python 3.11 with no date announced;
/// perl 5.30 past with no date.
pub fn first() -> [Product<'static>; 3] {
    [
        (
            "django",
            &["pkg:pypi/django", "pkg:github/django/django"],
            &[
                ("3.2", Some("2024-04-01"), true),
                ("5.2", Some("2031-10-31"), false),
            ],
        ),
        (
            "python",
            &["pkg:deb/debian/python3.11"],
            &[("3.11", None, false)],
        ),
        (
            "perl",
            &["pkg:deb/debian/perl-base"],
            &[("5.30", None, true)],
        ),
    ]
}

/// The newer data moves django 5.2's end of life into the past.
pub fn newer() -> [Product<'static>; 3] {
    let [_, python, perl] = first();
    [
        (
            "django",
            &["pkg:pypi/django"],
            &[
                ("3.2", Some("2024-04-01"), true),
                ("5.2", Some("2025-01-31"), true),
            ],
        ),
        python,
        perl,
    ]
}

/// One checked artifact (1) with six distinct packages: django 3.2 (past, with a twin row) and 5.2,
/// python3.11, perl-base 5.30 (past, undated), a near name and one with no purl.
pub async fn fleet(sql: &mut PgConnection) -> TestResult {
    let db = grype_db(sql).await?;
    connection(sql, A, "https://registry-a.example", "status = 'ok'").await?;
    checked(sql, &db, &[(1, A, false)]).await?;
    let rows = [
        ("django", "3.2.25", "python", Some("pkg:pypi/django@3.2.25")),
        ("django", "3.2.25", "python", Some("pkg:pypi/django@3.2.25")),
        ("django", "5.2.1", "python", Some("pkg:pypi/django@5.2.1")),
        (
            "python3.11",
            "3.11.2-6",
            "deb",
            Some("pkg:deb/debian/python3.11@3.11.2-6?arch=amd64"),
        ),
        (
            "perl-base",
            "5.30.0-9",
            "deb",
            Some("pkg:deb/debian/perl-base@5.30.0-9"),
        ),
        ("djangoo", "3.2", "python", Some("pkg:pypi/djangoo@3.2")),
        ("busybox", "1.36", "binary", None),
    ];
    packages(sql, 1, &rows).await?;
    query("UPDATE inventory.sboms SET package_count = 6 WHERE artifact_id = $1::uuid")
        .bind(id(1))
        .execute(sql)
        .await?;
    Ok(())
}

/// Artifact 2, discovered with no SBOM yet.
pub async fn without_sbom(sql: &mut PgConnection) -> TestResult {
    artifact(sql, 2, A, None, false).await
}

pub async fn snapshots(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(
        query_scalar("SELECT count(*) FROM enrichment.snapshots WHERE source = 'end_of_life'")
            .fetch_one(sql)
            .await?,
    )
}

/// Waits until there are `wanted` end-of-life snapshots.
pub async fn snapshots_become(sql: &mut PgConnection, wanted: i64) -> TestResult<bool> {
    let started = Instant::now();
    while started.elapsed() < WITHIN {
        if snapshots(sql).await? == wanted {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

/// Each package of artifact 1 as `<name> <version>`, with its `end_of_life`.
pub fn joined(server: &Server, session: &str) -> TestResult<Vec<(String, Value)>> {
    let path = format!("/api/v1/artifacts/{}/packages?limit=100", id(1));
    let page = get(server, &path, session)?;
    Ok((page["items"].as_array().into_iter().flatten())
        .map(|item| {
            let text = |field: &str| item[field].as_str().unwrap_or_default().to_owned();
            (
                format!("{} {}", text("name"), text("version")),
                item["end_of_life"].clone(),
            )
        })
        .collect())
}

/// The `end_of_life` of package `name`; null when it is not listed.
pub fn status_of(packages: &[(String, Value)], name: &str) -> Value {
    packages
        .iter()
        .find(|(found, _)| found == name)
        .map_or(Value::Null, |(_, end_of_life)| end_of_life.clone())
}

/// The Software detail of artifact 1.
pub fn detail(server: &Server, session: &str) -> TestResult<Value> {
    detail_of(server, session, 1)
}

/// The Software detail of artifact `n`.
pub fn detail_of(server: &Server, session: &str, n: u32) -> TestResult<Value> {
    get(server, &format!("/api/v1/artifacts/{}", id(n)), session)
}

/// The detail's provenance source `end_of_life`.
pub fn source(detail: &Value) -> TestResult<Value> {
    (detail["provenance"]["sources"]
        .as_array()
        .into_iter()
        .flatten())
    .find(|source| source["name"] == "end_of_life")
    .cloned()
    .ok_or_else(|| format!("no end_of_life source: {detail}").into())
}

/// The detail's `end_of_life` freshness entry.
pub fn freshness(detail: &Value) -> TestResult<Value> {
    (detail["provenance"]["freshness"]
        .as_array()
        .into_iter()
        .flatten())
    .find(|entry| entry["feed"] == "end_of_life")
    .cloned()
    .ok_or_else(|| format!("no end_of_life freshness: {detail}").into())
}

/// The SBOM and scan jobs by kind: a re-join enqueues none.
pub async fn jobs(sql: &mut PgConnection) -> TestResult<Vec<(String, i64)>> {
    Ok(query_as(
        "SELECT kind, count(*) FROM river.river_job \
         WHERE kind IN ('inventory.sbom', 'scan.artifact') GROUP BY kind ORDER BY kind",
    )
    .fetch_all(sql)
    .await?)
}
