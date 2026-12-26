//! Story 2.10 findings tests (`test-db` step, served binary, rows written by SQL): the list groups
//! places into issues with fleet-wide counts and keyset pages; removed and orphaned places are left
//! out. NOTE: the 20 min interval keeps a second tick away from the rows.

use crate::blackbox::{
    TestResult,
    findings::{Finding, checked, finding, get, grype_db, place, served},
    posture::{connection, timestamp},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const DELETED: &str = "00000000-0000-7000-8000-00000000000d";
const LOG4J: &str = "CVE-2021-44228";
const MIXED: &str = "CVE-2022-0001";
const QUIET: &str = "CVE-2023-0003";
const OPENSSL: &str = "CVE-2024-0004";
const ORPHANED: &str = "CVE-2025-0009";
const WIDE: &str = "CVE-2026-9999";

const LOG4J_TEXT: &str = "Apache Log4j2 JNDI features do not protect against attacker-controlled \
    LDAP endpoints. An attacker can execute arbitrary code.";

/// Artifacts 1 and 2 on A (2 a package version), 3 removed, 4 orphaned. 31 issues: 2 critical,
/// 26 medium, 1 low, 1 negligible and 1 not rated; artifact 1 was scanned before 2.
async fn fleet(sql: &mut PgConnection, db: &str) -> TestResult {
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    connection(sql, DELETED, "https://deleted.example", ok).await?;
    checked(
        sql,
        db,
        &[
            (1, A, false),
            (2, A, false),
            (3, A, true),
            (4, DELETED, false),
        ],
    )
    .await?;
    place(sql, 1, "payments-api", &["latest", "3.4.1"]).await?;
    place(sql, 2, "billing", &["1.0.0"]).await?;
    query(
        "UPDATE inventory.artifacts SET artifact_type = 'package', ecosystem = 'npm', \
         version = '2.0.0' WHERE id = '00000000-0000-7000-8000-000000000002'",
    )
    .execute(&mut *sql)
    .await?;
    query(
        "UPDATE scan.scans SET evaluated_at = now() - interval '1 hour' \
         WHERE artifact_id = '00000000-0000-7000-8000-000000000001'",
    )
    .execute(&mut *sql)
    .await?;
    let log4j = Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        purl: Some("pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0"),
        description: Some(LOG4J_TEXT),
        fix_state: "fixed",
        fix_versions: &["2.17.1", "2.12.4"],
        ..Finding::new(LOG4J, "critical")
    };
    for n in [1, 2, 3] {
        finding(sql, n, &log4j).await?;
    }
    let high = Finding {
        description: Some("The high record. More."),
        fix_state: "fixed",
        fix_versions: &["1.2.4"],
        ..Finding::new(MIXED, "high")
    };
    finding(sql, 1, &high).await?;
    let critical = Finding {
        description: Some("The critical record! More."),
        fix_state: "not-fixed",
        ..Finding::new(MIXED, "critical")
    };
    finding(sql, 2, &critical).await?;
    finding(sql, 1, &Finding::new(QUIET, "low")).await?;
    for (n, arch) in [(1, "amd64"), (2, "arm64"), (2, "arm64v8")] {
        let purl = format!("pkg:deb/debian/openssl@3.0.11?arch={arch}&distro=debian-12");
        let openssl = Finding {
            name: "openssl",
            version: "3.0.11",
            package_type: "deb",
            purl: Some(&purl),
            fix_state: "fixed",
            fix_versions: if n == 1 { &["3.0.12"] } else { &["3.0.13"] },
            ..Finding::new(OPENSSL, "medium")
        };
        finding(sql, n, &openssl).await?;
    }
    for n in [1, 2] {
        finding(sql, n, &Finding::new(WIDE, "medium")).await?;
    }
    finding(sql, 4, &Finding::new(ORPHANED, "critical")).await?;
    let ids: Vec<String> = (1000..1026).map(|n| format!("CVE-2026-{n}")).collect();
    for (index, id) in ids.iter().enumerate() {
        let severity = match index {
            24 => "negligible",
            25 => "unrated",
            _ => "medium",
        };
        finding(sql, 1, &Finding::new(id, severity)).await?;
    }
    query("DELETE FROM inventory.connections WHERE id = $1::uuid")
        .bind(DELETED)
        .execute(sql)
        .await?;
    Ok(())
}

fn keys(list: &Value) -> Vec<String> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            item["vulnerability_id"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

#[sqlx::test(migrations = false)]
async fn the_findings_list_groups_places_and_counts(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "issues").await?;
    let mut sql = store.sql().await?;
    let empty = get(&server, "/api/v1/findings", &auditor)?;
    assert_eq!(empty["items"], json!([]));
    assert_eq!(empty["page"]["total"], 0);
    assert_eq!(empty["page"]["counts"]["open"], 0);

    let db = grype_db(&mut sql).await?;
    fleet(&mut sql, &db).await?;
    let first = get(&server, "/api/v1/findings", &auditor)?;
    let counts = json!({
        "groups": { "licence": 0, "critical": 2, "high": 0, "medium": 26, "low": 1,
                    "negligible": 1, "unrated": 1 },
        "exploited": 0,
        "statuses": { "untriaged": 31, "not_affected": 0, "mitigated": 0, "accepted": 0,
                      "fix_planned": 0 },
        "open": 31, "reviewed": 0, "decided": 0, "needs_attention": 2,
    });
    assert_eq!(first["page"]["counts"], counts, "the orphan is not counted");
    assert_eq!(first["page"]["total"], 31);
    let mediums: Vec<String> = (1000..1024).map(|n| format!("CVE-2026-{n}")).collect();
    let mut expected = [LOG4J, MIXED, OPENSSL, WIDE].map(str::to_owned).to_vec();
    expected.extend(mediums[..21].iter().cloned());
    assert_eq!(keys(&first), expected, "group, most places, then key ID");

    // One issue across its present places; its sentence, source and fix from the record.
    let activated: i64 = query_scalar(
        "SELECT floor(extract(epoch FROM activated_at) * 1000000)::bigint \
         FROM feeds.grype_databases WHERE version = $1",
    )
    .bind(&db)
    .fetch_one(&mut sql)
    .await?;
    let log4j = &first["items"][0];
    let retrieved = timestamp(&log4j["sentence"]["retrieved_at"])?;
    assert_eq!(retrieved.as_microsecond(), activated);
    let id = log4j["id"].as_str().ok_or("no id")?.to_owned();
    assert!(!id.is_empty() && id.len() <= 64, "{id}");
    let mut log4j = log4j.clone();
    log4j["id"] = Value::Null;
    log4j["sentence"]["retrieved_at"] = Value::Null;
    assert_eq!(
        log4j,
        json!({
            "id": null, "vulnerability_id": LOG4J,
            "package": { "name": "log4j-core", "version": "2.17.0", "type": "java-archive",
                         "purl": "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0" },
            "group": "critical", "kev": false, "places": 2,
            "first_place": { "name": "billing", "version": "2.0.0" },
            "triage_status": "untriaged", "mixed": 0, "own_decisions": 0,
            "needs_attention": true,
            "sentence": { "text": "Apache Log4j2 JNDI features do not protect against attacker-controlled LDAP endpoints.",
                          "source": "grype_db", "retrieved_at": null },
            "fix": { "state": "fixed", "versions": ["2.17.1", "2.12.4"] },
            "sources": ["grype_db"],
            "details": { "aliases": [LOG4J] },
        })
    );
    // Mixed severities: the group is the highest, and its sentence and fix come from that place.
    let mixed = &first["items"][1];
    assert_eq!(mixed["group"], "critical");
    assert_eq!(mixed["places"], 2);
    assert_eq!(mixed["sentence"]["text"], "The critical record!");
    assert_eq!(
        mixed["fix"],
        json!({ "state": "not-fixed", "versions": [] })
    );
    // purl qualifiers never split an issue; the purl is shown without them.
    let openssl = &first["items"][2];
    assert_eq!(openssl["places"], 2);
    assert_eq!(openssl["package"]["purl"], "pkg:deb/debian/openssl@3.0.11");
    assert_eq!(openssl["needs_attention"], false);
    // Equal severities: the fix comes from the latest scan.
    assert_eq!(
        openssl["fix"],
        json!({ "state": "fixed", "versions": ["3.0.13"] })
    );
    // A place without a package version: its lowest tag is the version.
    assert_eq!(
        first["items"][4]["first_place"],
        json!({ "name": "payments-api", "version": "3.4.1" })
    );

    let cursor = first["page"]["next_cursor"].as_str().ok_or("no cursor")?;
    let second = get(
        &server,
        &format!("/api/v1/findings?cursor={cursor}"),
        &auditor,
    )?;
    let mut rest = mediums[21..].to_vec();
    rest.extend([QUIET, "CVE-2026-1024", "CVE-2026-1025"].map(str::to_owned));
    assert_eq!(keys(&second), rest);
    assert_eq!(second["page"]["total"], 31);
    assert!(
        second["page"].get("next_cursor").is_none(),
        "{}",
        second["page"]
    );
    let quiet = &second["items"][3];
    assert_eq!(quiet["group"], "low");
    assert!(quiet.get("sentence").is_none(), "no description: {quiet}");
    let groups: Vec<&str> = second["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["group"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        groups,
        ["medium", "medium", "medium", "low", "negligible", "unrated"]
    );

    // The filter narrows the list and its total, never the counts; the IDs stay the same.
    let attention = get(
        &server,
        "/api/v1/findings?needs_attention=true&limit=1",
        &auditor,
    )?;
    assert_eq!(keys(&attention), [LOG4J]);
    assert_eq!(attention["items"][0]["id"], id.as_str());
    assert_eq!(attention["page"]["total"], 2);
    assert_eq!(attention["page"]["counts"], counts);
    let cursor = attention["page"]["next_cursor"]
        .as_str()
        .ok_or("no cursor")?;
    let path = format!("/api/v1/findings?needs_attention=true&limit=1&cursor={cursor}");
    let last = get(&server, &path, &auditor)?;
    assert_eq!(keys(&last), [MIXED]);

    for bad in ["cursor=not-a-cursor", "cursor=W10", "limit=0", "limit=101"] {
        let path = format!("/api/v1/findings?{bad}");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 400, "{bad}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "invalid_request");
        if bad.starts_with("cursor=") {
            assert!(
                message.starts_with("The findings list is not valid:"),
                "{message}"
            );
        }
    }
    let unauthenticated = server.send("GET", "/api/v1/findings", &[], "")?;
    assert_eq!(unauthenticated.status, 401);
    Ok(())
}
