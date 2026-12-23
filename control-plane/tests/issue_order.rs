//! Story 5.1 order tests (`test-db` step, served binary): the list and its pages follow the order of the
//! amendment, and new enrichment or a changed severity changes it without a match.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::json;
use sqlx::{PgConnection, PgPool, query, query_scalar};

use crate::{
    blackbox::{
        Server, TestResult, becomes_true,
        enrichment_rows::{epss, kev},
        enrichment_stub::EnrichmentStub,
        findings::{Finding, checked, finding, get, grype_db, served},
        posture::connection,
    },
    enrichment_issues,
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const WITHIN: Duration = Duration::from_secs(60);

/// Artifacts 1 and 2 in scope, both checked.
async fn artifacts(sql: &mut PgConnection) -> TestResult {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    checked(sql, &db, &[(1, A, false), (2, A, false)]).await
}

/// `ID name` of every issue, read in pages of `limit`.
fn listed(server: &Server, session: &str, limit: usize) -> TestResult<Vec<String>> {
    let mut issues = Vec::new();
    let mut cursor = String::new();
    loop {
        let list = get(
            server,
            &format!("/api/v1/findings?limit={limit}{cursor}"),
            session,
        )?;
        for item in list["items"].as_array().ok_or("no items")? {
            let id = item["vulnerability_id"].as_str().unwrap_or_default();
            let name = item["package"]["name"].as_str().unwrap_or_default();
            issues.push(format!("{id} {name}"));
        }
        match list["page"]["next_cursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => return Ok(issues),
        }
    }
}

#[sqlx::test(migrations = false)]
async fn the_list_sorts_by_group_exploited_epss_places_and_key(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "issueorder").await?;
    let mut sql = store.sql().await?;
    artifacts(&mut sql).await?;
    // The IDs run against the expected order, so the key alone never gives it.
    let high = |id| Finding::new(id, "high");
    let capital = Finding {
        name: "Lib",
        ..high("CVE-2026-0004")
    };
    for issue in [
        high("CVE-2026-0009"),
        high("CVE-2026-0008"),
        high("CVE-2026-0007"),
        high("CVE-2026-0005"),
        high("CVE-2026-0004"),
        capital,
        high("CVE-2026-0003"),
        high("CVE-2026-0002"),
        high("CVE-2026-0001"),
        Finding::new("CVE-2026-0010", "critical"),
        Finding::new("CVE-2026-0011", "negligible"),
        Finding::new("CVE-2026-0012", "unrated"),
    ] {
        finding(&mut sql, 1, &issue).await?;
    }
    for id in ["CVE-2026-0005", "CVE-2026-0002"] {
        finding(&mut sql, 2, &high(id)).await?;
    }
    // One issue in two places: only the second package of the second place has the high value.
    for (n, arch) in [(1, "a"), (2, "a"), (2, "b")] {
        let purl = format!("pkg:npm/lib@1.0.0?arch={arch}");
        let issue = Finding {
            purl: Some(&purl),
            ..high("CVE-2026-0006")
        };
        finding(&mut sql, n, &issue).await?;
    }
    query(
        "UPDATE scan.findings SET aliases = ARRAY[vulnerability_id, \
         CASE WHEN purl LIKE '%arch=b' THEN 'CVE-2025-0004' ELSE 'CVE-2025-0002' END] \
         WHERE vulnerability_id = 'CVE-2026-0006'",
    )
    .execute(&mut sql)
    .await?;
    query("UPDATE scan.findings SET aliases = ARRAY['CVE-2025-0003', 'CVE-2025-0005', $1] WHERE vulnerability_id = $1")
        .bind("CVE-2026-0007")
        .execute(&mut sql)
        .await?;
    kev(&mut sql, "2026.12.10", &[("CVE-2026-0009", "2026-12-01")]).await?;
    epss(
        &mut sql,
        "2026-12-10",
        &[
            ("CVE-2026-0009", "0.01"),
            ("CVE-2026-0008", "0.9"),
            ("CVE-2025-0003", "0.05"),
            ("CVE-2025-0005", "0.5"),
            ("CVE-2025-0002", "0.02"),
            ("CVE-2025-0004", "0.4"),
            ("CVE-2026-0005", "0.1"),
            ("CVE-2026-0004", "0.10"),
            ("CVE-2026-0003", "0"),
            ("CVE-2026-0012", "0.99"),
        ],
    )
    .await?;
    let expected = [
        "CVE-2026-0010 lib", // critical, without an EPSS value
        "CVE-2026-0009 lib", // exploited, EPSS 0.01
        "CVE-2026-0008 lib", // 0.9
        "CVE-2026-0007 lib", // aliases with 0.05 and 0.5
        "CVE-2026-0006 lib", // 0.02, and 0.4 for one package of one place
        "CVE-2026-0005 lib", // 0.1 in 2 places
        "CVE-2026-0004 Lib", // 0.10 in 1 place, by package name byte by byte
        "CVE-2026-0004 lib",
        "CVE-2026-0003 lib", // 0
        "CVE-2026-0002 lib", // no value, 2 places
        "CVE-2026-0001 lib", // no value, 1 place
        "CVE-2026-0011 lib", // negligible
        "CVE-2026-0012 lib", // not rated yet, whatever its EPSS value
    ];
    assert_eq!(listed(&server, &auditor, 100)?, expected);
    for limit in [1, 5] {
        assert_eq!(
            listed(&server, &auditor, limit)?,
            expected,
            "pages of {limit}"
        );
    }

    let key = json!({ "rank": 2, "places": 1, "vulnerability_id": "CVE-2026-0008", "name": "lib",
        "version": "1.0.0", "package_type": "npm" });
    let mut before_this_story = key.clone();
    before_this_story["kev_rank"] = json!(1);
    let mut forged = key;
    forged["lead_rank"] = json!(1);
    forged["epss_rank"] = json!("NaN");
    for cursor in [before_this_story, forged] {
        let encoded = URL_SAFE_NO_PAD.encode(cursor.to_string());
        let path = format!("/api/v1/findings?cursor={encoded}");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 400, "{cursor}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request");
    }
    Ok(())
}

/// What a new match would add: scan jobs, and the evaluation time of each artifact.
async fn matches(sql: &mut PgConnection) -> TestResult<(i64, Vec<String>)> {
    let jobs = query_scalar("SELECT count(*) FROM river.river_job WHERE kind = 'scan.artifact'")
        .fetch_one(&mut *sql)
        .await?;
    let evaluated = query_scalar("SELECT evaluated_at::text FROM scan.scans ORDER BY artifact_id")
        .fetch_all(sql)
        .await?;
    Ok((jobs, evaluated))
}

/// The control plane itself fetches and activates each snapshot, so a match it queued would show.
#[sqlx::test(migrations = false)]
async fn a_new_snapshot_or_severity_changes_the_order_without_a_match(
    superuser: PgPool,
) -> TestResult {
    let stub = EnrichmentStub::start()?;
    let (store, server, auditor) =
        enrichment_issues::served(&superuser, "issuereorder", &stub).await?;
    let mut sql = store.sql().await?;
    artifacts(&mut sql).await?;
    let [one, two, wide] = ["CVE-2026-0001", "CVE-2026-0002", "CVE-2026-0003"];
    for (n, id) in [(1, one), (1, two), (1, wide), (2, wide)] {
        finding(&mut sql, n, &Finding::new(id, "medium")).await?;
    }
    let before = matches(&mut sql).await?;
    let order = || -> TestResult<Vec<String>> {
        let issues = listed(&server, &auditor, 100)?;
        Ok(issues
            .iter()
            .map(|issue| issue.replace(" lib", ""))
            .collect())
    };
    let becomes = |expected: [&str; 3], why: &str| -> TestResult {
        let reached = becomes_true(WITHIN, || Ok(order()? == expected))?;
        assert!(reached, "{why}: {:?}\n{}", order()?, server.log());
        Ok(())
    };
    assert_eq!(order()?, [wide, one, two], "no snapshot: places, then key");
    stub.publish_epss("2026-12-10", &[(two, "0.2"), (one, "0.1")]);
    becomes([two, one, wide], "the first EPSS snapshot")?;
    stub.publish_epss("2026-12-11", &[(two, "0.2"), (one, "0.3")]);
    becomes([one, two, wide], "a newer one")?;
    stub.publish_kev(
        "2026.12.11",
        "2026-12-11T20:00:00Z",
        &[(wide, "2026-12-11")],
    );
    becomes([wide, one, two], "a KEV snapshot")?;
    assert_eq!(
        matches(&mut sql).await?,
        before,
        "no SBOM was matched again"
    );
    // As a re-evaluation writes it.
    query("UPDATE scan.findings SET severity = 'high' WHERE vulnerability_id = $1")
        .bind(two)
        .execute(&mut sql)
        .await?;
    assert_eq!(order()?, [two, wide, one], "a higher severity");
    Ok(())
}
