//! Story 5.2 filter tests (`test-db` step, served binary): the type, status, group and search filters
//! narrow the list in SQL, page with it, and each count beside them leaves out its own filter.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query};

use crate::blackbox::{
    TestResult,
    findings::{Finding, checked, finding, get, grype_db, served},
    posture::connection,
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const LOG4J: &str = "CVE-2021-44228";
const LITERAL: &str = "CVE-2026-0101";
const LOW: &str = "CVE-2026-0102";
const HIGHS: [&str; 3] = ["CVE-2026-0001", "CVE-2026-0002", "CVE-2026-0003"];

/// Six issues: log4j-core (critical) in artifacts 1 and 2, only the second place with a GHSA alias;
/// three high ones in `lib`, one medium in `a%b_c` and one low in `lib`, all in artifact 1.
async fn fleet(sql: &mut PgConnection) -> TestResult {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    checked(sql, &db, &[(1, A, false), (2, A, false)]).await?;
    let log4j = Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        ..Finding::new(LOG4J, "critical")
    };
    finding(sql, 1, &log4j).await?;
    finding(sql, 2, &log4j).await?;
    query(
        "UPDATE scan.findings SET aliases = aliases || 'GHSA-jfh8-c2jp-5v3q'::text \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000002'",
    )
    .execute(&mut *sql)
    .await?;
    for id in HIGHS {
        finding(sql, 1, &Finding::new(id, "high")).await?;
    }
    let literal = Finding {
        name: "a%b_c",
        ..Finding::new(LITERAL, "medium")
    };
    finding(sql, 1, &literal).await?;
    finding(sql, 1, &Finding::new(LOW, "low")).await
}

fn keys(list: &Value) -> Vec<&str> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["vulnerability_id"].as_str())
        .collect()
}

fn groups(critical: i64, high: i64, medium: i64, low: i64) -> Value {
    json!({ "licence": 0, "critical": critical, "high": high, "medium": medium, "low": low,
            "negligible": 0, "unrated": 0 })
}

fn untriaged(count: i64) -> Value {
    json!({ "untriaged": count, "not_affected": 0, "mitigated": 0, "accepted": 0, "fix_planned": 0 })
}

fn kinds(all: i64) -> Value {
    json!({ "all": all, "vulnerability": all, "licence": 0 })
}

#[sqlx::test(migrations = false)]
async fn the_filters_narrow_the_list_and_its_counts(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "issuefilters").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;
    let list = |filters: &str| get(&server, &format!("/api/v1/findings?{filters}"), &auditor);
    let all = [LOG4J, HIGHS[0], HIGHS[1], HIGHS[2], LITERAL, LOW];

    let everything = list("")?;
    assert_eq!(keys(&everything), all);
    let fleet_wide = &everything["page"]["counts"];
    assert_eq!(fleet_wide["needs_attention"], 1);
    assert_eq!(fleet_wide["groups"], groups(1, 3, 1, 1));
    assert_eq!(fleet_wide["statuses"], untriaged(6));

    for (search, expected) in [
        ("ghsa-jfh8", vec![LOG4J]),
        ("cve-2021-44228", vec![LOG4J]),
        ("log4j-core%202.17", vec![LOG4J]),
        ("LOG4J-CORE@2.17", vec![LOG4J]),
        ("%25", vec![LITERAL]),
        ("_", vec![LITERAL]),
        ("lib%201.0", vec![HIGHS[0], HIGHS[1], HIGHS[2], LOW]),
        ("no-such-package", vec![]),
        ("", all.to_vec()),
        ("%20%20", all.to_vec()),
    ] {
        let found = list(&format!("q={search}"))?;
        assert_eq!(keys(&found), expected, "q={search}");
        assert_eq!(found["page"]["total"], expected.len(), "q={search}");
        assert_eq!(&found["page"]["counts"], fleet_wide, "q={search}");
    }

    // Each count leaves out its own filter, and the total has them all.
    let high = list("q=lib&kind=vulnerability&status=untriaged&group=high")?;
    assert_eq!(keys(&high), HIGHS);
    assert_eq!(high["page"]["total"], 3);
    assert_eq!(&high["page"]["counts"], fleet_wide);
    assert_eq!(
        high["page"]["matching"],
        json!({ "groups": groups(0, 3, 0, 1), "kinds": kinds(4), "statuses": untriaged(4) })
    );
    let mitigated = list("q=lib&status=mitigated")?;
    assert_eq!(keys(&mitigated), Vec::<&str>::new());
    assert_eq!(mitigated["page"]["total"], 0);
    assert_eq!(
        mitigated["page"]["matching"],
        json!({ "groups": groups(0, 0, 0, 0), "kinds": kinds(4), "statuses": untriaged(4) })
    );
    let licences = list("kind=licence")?;
    assert_eq!(licences["page"]["total"], 0);
    assert_eq!(
        licences["page"]["matching"],
        json!({ "groups": groups(0, 0, 0, 0), "kinds": kinds(6), "statuses": untriaged(0) })
    );
    let attention = list("needs_attention=true&q=lib")?;
    assert_eq!(attention["page"]["total"], 0);
    assert_eq!(attention["page"]["counts"]["needs_attention"], 1);
    assert_eq!(attention["page"]["matching"]["groups"], groups(0, 0, 0, 0));
    let second = list("artifact_id=00000000-0000-7000-8000-000000000002")?;
    assert_eq!(keys(&second), [LOG4J]);
    assert_eq!(second["page"]["matching"]["kinds"], kinds(1));

    // The pages of a filtered list: no repeat and no gap.
    let mut paged = Vec::new();
    let mut cursor = String::new();
    loop {
        let page = list(&format!("q=lib&limit=1{cursor}"))?;
        assert_eq!(page["page"]["total"], 4);
        paged.extend(keys(&page).into_iter().map(str::to_owned));
        match page["page"]["next_cursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => break,
        }
    }
    assert_eq!(paged, [HIGHS[0], HIGHS[1], HIGHS[2], LOW]);

    let long = format!("q={}", "a".repeat(201));
    for bad in [
        "status=open",
        "group=severe",
        "kind=license",
        "q=a%00",
        &long,
    ] {
        let path = format!("/api/v1/findings?{bad}");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 400, "{bad}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request", "{bad}");
    }
    assert_eq!(list(&long[..202])?["page"]["total"], 0, "200 characters");
    Ok(())
}
