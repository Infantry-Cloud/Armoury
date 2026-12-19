//! Story 2.11 Software read tests (`test-db` step, served binary, rows written by SQL): the list
//! pages the software in scope with its state, step and issue count; the detail adds its packages,
//! build time, trend, audit trail and provenance; a failure shows its reason and retry.
//! NOTE: the 20 min interval keeps a second tick away from the rows.

use crate::blackbox::{
    TestResult,
    findings::{Finding, finding, get, grype_db, place, served},
    posture::{artifact, connection, sbom, scan},
    software::{entry, id, job_for, packages},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sqlx::{PgConnection, query};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const DELETED: &str = "00000000-0000-7000-8000-00000000000d";

fn names(list: &Value) -> Vec<String> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// 30 in scope on A (`app-01` to `app-30`), 2 removed and 1 orphaned. 1 checked with 2 issues
/// (3 findings), 2 reads its packages, 3 waits its turn, 4's scan retries, 5 has no package.
async fn fleet(sql: &mut PgConnection, db: &str) -> TestResult {
    let ok = "status = 'ok', last_success_at = now() - interval '3 minutes'";
    connection(sql, A, "https://registry-a.example:5000", ok).await?;
    connection(sql, DELETED, "https://deleted.example", ok).await?;
    for n in 1..=32 {
        artifact(sql, n, A, None, n > 30).await?;
        place(sql, n, &format!("app-{n:02}"), &[]).await?;
    }
    artifact(sql, 33, DELETED, None, false).await?;
    for n in [1, 5] {
        sbom(sql, n, "done").await?;
        scan(sql, n, "done", db).await?;
    }
    for (purl, vulnerability) in [("a", "CVE-1"), ("b", "CVE-1"), ("a", "CVE-2")] {
        let purl = format!("pkg:npm/lib@1.0.0?{purl}");
        let found = Finding {
            purl: Some(&purl),
            ..Finding::new(vulnerability, "high")
        };
        finding(sql, 1, &found).await?;
    }
    query("UPDATE inventory.sboms SET package_count = 0 WHERE artifact_id = $1::uuid")
        .bind(id(5))
        .execute(&mut *sql)
        .await?;
    job_for(sql, "inventory.sbom", "running", 2, 1, "0 seconds").await?;
    job_for(sql, "inventory.sbom", "available", 3, 0, "0 seconds").await?;
    sbom(sql, 4, "done").await?;
    scan(sql, 4, "scan_failed", db).await?;
    job_for(sql, "scan.artifact", "retryable", 4, 3, "1 hour").await?;
    query("DELETE FROM inventory.connections WHERE id = $1::uuid")
        .bind(DELETED)
        .execute(sql)
        .await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_list_pages_states_steps_and_issue_counts(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "software").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    fleet(&mut sql, &db).await?;

    let first = get(&server, "/api/v1/artifacts", &auditor)?;
    assert_eq!(first["page"]["total"], 30, "removed and orphaned are out");
    let expected: Vec<String> = (1..=25).map(|n| format!("app-{n:02}")).collect();
    assert_eq!(names(&first), expected);
    let item = |n: usize| first["items"][n - 1].clone();
    assert_eq!(
        item(1),
        json!({
            "id": id(1), "name": "app-01", "version": "000000000000", "type": "image",
            "source": { "kind": "registry", "connection_id": A, "host": "registry-a.example:5000" },
            "state": "checked", "issues": 2, "package_count": 3,
        })
    );
    assert_eq!(item(2)["step"], "reading_packages");
    assert_eq!(item(2)["state"], "waiting");
    assert_eq!(item(3)["step"], "waiting");
    assert_eq!(item(4)["state"], "failed");
    assert!(item(4).get("step").is_none() && item(4).get("issues").is_none());
    assert_eq!(
        (item(5)["issues"].clone(), item(5)["package_count"].clone()),
        (json!(0), json!(0))
    );
    assert!(item(6).get("step").is_none() && item(6).get("package_count").is_none());

    let cursor = first["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let second = get(
        &server,
        &format!("/api/v1/artifacts?cursor={cursor}"),
        &auditor,
    )?;
    let rest: Vec<String> = (26..=30).map(|n| format!("app-{n:02}")).collect();
    assert_eq!(names(&second), rest);
    assert_eq!(second["page"], json!({ "total": 30 }));

    let posture = get(&server, "/api/v1/posture", &auditor)?;
    assert_eq!(posture["provenance"]["coverage"]["in_scope"], 30);
    for bad in ["cursor=not-a-cursor", "cursor=W10", "limit=0", "limit=101"] {
        let path = format!("/api/v1/artifacts?{bad}");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 400, "{bad}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_detail_has_packages_built_trend_trail_and_provenance(
    superuser: sqlx::PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "software_detail").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    fleet(&mut sql, &db).await?;
    query(
        "UPDATE inventory.sboms SET built_at = '2026-11-30T08:15:00Z', direct_count = 1, \
         caveats = '{no_lock_file}' WHERE artifact_id = $1::uuid",
    )
    .bind(id(1))
    .execute(&mut sql)
    .await?;
    place(&mut sql, 1, "app-01", &["latest", "3.4.1"]).await?;
    let lib = Some("pkg:npm/lib@1.0.0");
    let rows = [
        ("lib", "1.0.0", "npm", lib),
        ("lib", "1.0.0", "npm", lib),
        ("busybox", "1.36", "apk", None),
        ("musl", "1.2.5", "apk", Some("pkg:apk/musl@1.2.5")),
    ];
    packages(&mut sql, 1, &rows).await?;
    let none = json!({});
    entry(
        &mut sql,
        1,
        "sbom.generated",
        json!({ "package_count": 3 }),
        json!({ "syft": "1.57.2" }),
        "system:inventory",
    )
    .await?;
    let tools = json!({ "grype": "0.122.1", "grype_db": db });
    entry(
        &mut sql,
        1,
        "scan.completed",
        json!({ "finding_count": 3 }),
        tools,
        "system:scan",
    )
    .await?;
    let asked = json!({ "user_name": "ada" });
    entry(
        &mut sql,
        1,
        "artifact.check_requested",
        asked,
        none,
        "user:test#analyst",
    )
    .await?;

    // Another artifact's issue stays out of this one's trend and issues.
    finding(&mut sql, 5, &Finding::new("CVE-9", "low")).await?;
    let detail = get(&server, &format!("/api/v1/artifacts/{}", id(1)), &auditor)?;
    assert_eq!(detail["version"], "3.4.1", "the lowest tag");
    assert_eq!(detail["digest"], format!("sha256:{:064x}", 1));
    assert_eq!(detail["tags"], json!(["latest", "3.4.1"]));
    assert_eq!(detail["built_at"], "2026-11-30T08:15:00Z");
    assert!(detail["last_checked_at"].is_string());
    assert_eq!(
        detail["packages"],
        json!({ "count": 3, "direct": 1, "indirect": 2 })
    );
    assert!(detail.get("failure").is_none());
    let trend = detail["issues_trend"].as_array().ok_or("no trend")?;
    assert_eq!(
        trend.last().map(|point| point["open"].clone()),
        Some(json!(2))
    );
    let provenance = &detail["provenance"];
    let sources: Vec<(&str, &str, i64)> = provenance["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|source| {
            let text = |name: &str| source[name].as_str().unwrap_or_default();
            (
                text("name"),
                text("version"),
                source["count"].as_i64().unwrap_or(-1),
            )
        })
        .collect();
    assert_eq!(
        sources,
        [
            ("syft", "1.57.2", 1),
            ("grype", "0.122.1", 1),
            ("grype_db", db.as_str(), 1)
        ]
    );
    assert_eq!(provenance["coverage"]["in_scope"], 1);
    assert_eq!(provenance["coverage"]["scanned"], 1);
    assert_eq!(provenance["caveats"], json!(["no_lock_file"]));
    assert_eq!(provenance["freshness"][1]["feed"], "sbom_index");

    let path = format!("/api/v1/artifacts/{}/packages?limit=2", id(1));
    let page = get(&server, &path, &auditor)?;
    assert_eq!(page["page"]["total"], 3, "twins are one package");
    assert_eq!(
        page["items"][0],
        json!({ "name": "busybox", "version": "1.36", "type": "apk",
            "end_of_life": { "status": "unknown" } }),
        "no end-of-life snapshot: unknown, with no source"
    );
    let cursor = page["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let last = get(&server, &format!("{path}&cursor={cursor}"), &auditor)?;
    assert_eq!(last["items"][0]["purl"], "pkg:apk/musl@1.2.5");

    let path = format!("/api/v1/artifacts/{}/audit-trail?limit=2", id(1));
    let trail = get(&server, &path, &auditor)?;
    assert_eq!(trail["page"]["total"], 3);
    let entries = |list: &Value| -> Vec<(String, String)> {
        list["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                (
                    item["entry_type"].as_str().unwrap_or_default().to_owned(),
                    item["actor"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    };
    let newest = [
        ("artifact.check_requested", "ada"),
        ("scan.completed", "armoury"),
    ];
    assert_eq!(
        entries(&trail),
        newest.map(|(kind, actor)| (kind.to_owned(), actor.to_owned()))
    );
    assert_eq!(trail["items"][1]["finding_count"], 3);
    assert_eq!(trail["items"][1]["tool_versions"]["grype"], "0.122.1");
    let cursor = trail["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let oldest = get(&server, &format!("{path}&cursor={cursor}"), &auditor)?;
    assert_eq!(
        entries(&oldest),
        [("sbom.generated".to_owned(), "armoury".to_owned())]
    );

    // The issues of one piece of software: the total narrows, the counts stay fleet-wide.
    let path = format!("/api/v1/findings?artifact_id={}", id(1));
    let issues = get(&server, &path, &auditor)?;
    assert_eq!(issues["page"]["total"], 2);
    assert_eq!(issues["page"]["counts"]["open"], 3);
    let mut keys: Vec<&str> = issues["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["vulnerability_id"].as_str().unwrap_or_default())
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["CVE-1", "CVE-2"]);

    for tail in ["packages", "audit-trail"] {
        let forged =
            URL_SAFE_NO_PAD.encode(json!({ "recorded_us": i64::MAX, "seq": 1 }).to_string());
        for cursor in ["not-a-cursor".to_owned(), "W10".to_owned(), forged] {
            let path = format!("/api/v1/artifacts/{}/{tail}?cursor={cursor}", id(1));
            let response = server.with_session("GET", &path, &auditor)?;
            assert_eq!(response.status, 400, "{path}: {}", response.body);
            assert_eq!(response.error()?.0, "invalid_request");
        }
    }

    for outside in [
        id(31),
        id(33),
        "00000000-0000-7000-8000-999999999999".to_owned(),
    ] {
        for tail in ["", "/packages", "/audit-trail"] {
            let path = format!("/api/v1/artifacts/{outside}{tail}");
            let response = server.with_session("GET", &path, &auditor)?;
            assert_eq!(response.status, 404, "{path}: {}", response.body);
        }
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_artifact_shows_its_reason_and_retry(superuser: sqlx::PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "software_failed").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    fleet(&mut sql, &db).await?;
    sbom(&mut sql, 6, "sbom_failed").await?;

    let scan_failed = get(&server, &format!("/api/v1/artifacts/{}", id(4)), &auditor)?;
    assert_eq!(scan_failed["state"], "failed");
    assert!(scan_failed.get("issues").is_none(), "never zero issues");
    let failure = &scan_failed["failure"];
    assert_eq!(
        (failure["stage"].clone(), failure["reason"].clone()),
        (json!("scan"), json!("test"))
    );
    assert_eq!(failure["attempt"], 3);
    assert!(failure["next_attempt_at"].is_string() && failure["at"].is_string());
    assert_eq!(scan_failed["provenance"]["coverage"]["failed"], 1);

    let sbom_failed = get(&server, &format!("/api/v1/artifacts/{}", id(6)), &auditor)?;
    assert_eq!(sbom_failed["failure"]["stage"], "sbom");
    assert!(
        sbom_failed["failure"].get("attempt").is_none(),
        "no retry is open"
    );
    assert_eq!(sbom_failed["packages"], json!({ "count": 0 }));

    let empty = get(&server, &format!("/api/v1/artifacts/{}", id(5)), &auditor)?;
    assert_eq!(
        (empty["state"].clone(), empty["issues"].clone()),
        (json!("checked"), json!(0))
    );
    assert_eq!(empty["package_count"], 0);
    Ok(())
}
