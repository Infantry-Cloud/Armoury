//! Story 5.1 detail tests (`test-db` step, served binary, rows written by SQL): `GET /api/v1/findings/{id}`
//! gives the issue as the list does, its position there and each input of the order with its source.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, query, query_scalar};

use crate::blackbox::{
    Server, TestResult,
    enrichment_rows::{epss, kev, osv},
    findings::{Finding, checked, finding, get, grype_db, resolve, served},
    posture::{connection, timestamp},
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const LISTED: &str = "CVE-2026-0042";
const GHSA: &str = "GHSA-hrxh-6v49-42gf";
const PLAIN: &str = "CVE-2026-0001";
const UNRATED: &str = "CVE-2026-0002";
const BY_OSV: &str = "GHSA-xxxx-yyyy-zzzz";
/// An alias of `BY_OSV` whose record is in another OSV snapshot; it sorts first, so it is the advisory.
const ADVISORY: &str = "GHSA-aaaa-bbbb-cccc";
const UNRATED_BY_OSV: &str = "GHSA-uuuu-vvvv-wwww";
/// A second scored alias of `LISTED`, with a lower value.
const LOWER: &str = "CVE-2026-0041";
const RULE: &str = "Actively exploited findings come first, then the highest EPSS value; findings \
    without an EPSS value come last. Among equals, the finding in the most places comes first, then the \
    first ID.";

fn detail(server: &Server, session: &str, issue: &Value) -> TestResult<Value> {
    let id = issue["id"].as_str().ok_or("no id")?;
    get(server, &format!("/api/v1/findings/{id}"), session)
}

fn items(server: &Server, session: &str) -> TestResult<Vec<Value>> {
    let list = get(server, "/api/v1/findings?limit=100", session)?;
    Ok(list["items"].as_array().ok_or("no items")?.clone())
}

fn item(items: &[Value], id: &str) -> TestResult<Value> {
    let found = items.iter().find(|item| item["vulnerability_id"] == id);
    Ok(found.ok_or("the issue is not listed")?.clone())
}

fn input_words(detail: &Value) -> Vec<&str> {
    let inputs = detail["order"]["inputs"].as_array().into_iter().flatten();
    inputs.filter_map(|input| input["words"].as_str()).collect()
}

/// Microseconds of the one time that `statement` selects.
async fn micros(sql: &mut PgConnection, statement: &'static str) -> TestResult<i64> {
    Ok(query_scalar(statement).fetch_one(sql).await?)
}

#[sqlx::test(migrations = false)]
async fn the_detail_explains_the_order(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "issuedetail").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(&mut sql, A, "https://registry-a.example", ok).await?;
    checked(&mut sql, &db, &[(1, A, false), (2, A, false)]).await?;
    for n in [1, 2] {
        finding(&mut sql, n, &Finding::new(PLAIN, "high")).await?;
    }
    finding(&mut sql, 1, &Finding::new(LISTED, "high")).await?;
    query("UPDATE scan.findings SET severity_source = $1, aliases = ARRAY[$3, $2, $1] WHERE vulnerability_id = $2")
        .bind(GHSA)
        .bind(LISTED)
        .bind(LOWER)
        .execute(&mut sql)
        .await?;
    let odd = Finding {
        name: "q\"uo\\te-\u{e9}",
        ..Finding::new(UNRATED, "unrated")
    };
    finding(&mut sql, 1, &odd).await?;
    finding(&mut sql, 1, &Finding::new(BY_OSV, "high")).await?;
    finding(&mut sql, 1, &Finding::new(UNRATED_BY_OSV, "unrated")).await?;
    query("UPDATE scan.findings SET source = 'osv' WHERE vulnerability_id IN ($1, $2)")
        .bind(BY_OSV)
        .bind(UNRATED_BY_OSV)
        .execute(&mut sql)
        .await?;
    query("UPDATE scan.findings SET aliases = ARRAY[$2, $1] WHERE vulnerability_id = $1")
        .bind(BY_OSV)
        .bind(ADVISORY)
        .execute(&mut sql)
        .await?;

    // Before any snapshot: no KEV or EPSS claim, only that no data is loaded.
    let before = detail(&server, &auditor, &item(&items(&server, &auditor)?, PLAIN)?)?;
    assert_eq!(
        input_words(&before),
        [
            "High, from CVE-2026-0001",
            "No KEV data is loaded",
            "No EPSS data is loaded"
        ]
    );
    assert_eq!(
        before["order"]["inputs"][2],
        json!({ "input": "epss", "source": "epss", "words": "No EPSS data is loaded" })
    );

    kev(&mut sql, "2026.12.11", &[(LISTED, "2026-12-01")]).await?;
    epss(&mut sql, "2026-12-11", &[(LOWER, "0.2"), (LISTED, "0.50")]).await?;
    let snapshots = [
        ("2026-12-10T08:15:30Z", BY_OSV),
        ("2026-12-11T08:15:30Z", ADVISORY),
        ("2026-12-12T08:15:30Z", UNRATED_BY_OSV),
    ];
    osv(&mut sql, &snapshots).await?;

    // Every listed issue: the same issue, and the position that the list gives it.
    let listed = items(&server, &auditor)?;
    let mut place = (Value::Null, 0);
    for issue in &listed {
        let found = detail(&server, &auditor, issue)?;
        assert_eq!(&found["issue"], issue);
        place = if place.0 == issue["group"] {
            (place.0, place.1 + 1)
        } else {
            (issue["group"].clone(), 1)
        };
        let size = listed.iter().filter(|i| i["group"] == place.0).count();
        let order = &found["order"];
        assert_eq!(
            (&order["group"], &order["position"], &order["group_size"]),
            (&place.0, &json!(place.1), &json!(size)),
            "{found}"
        );
    }

    let found = detail(&server, &auditor, &listed[0])?;
    let mut order = found["order"].clone();
    let times = [
        "SELECT floor(extract(epoch FROM activated_at) * 1000000)::bigint FROM feeds.grype_databases",
        "SELECT floor(extract(epoch FROM retrieved_at) * 1000000)::bigint FROM enrichment.snapshots \
         WHERE source = 'kev'",
        "SELECT floor(extract(epoch FROM retrieved_at) * 1000000)::bigint FROM enrichment.snapshots \
         WHERE source = 'epss'",
    ];
    for (index, statement) in times.into_iter().enumerate() {
        let retrieved = order["inputs"][index]["retrieved_at"].take();
        assert_eq!(
            timestamp(&retrieved)?.as_microsecond(),
            micros(&mut sql, statement).await?,
            "input {index}"
        );
    }
    assert_eq!(
        order,
        json!({
            "group": "high", "position": 1, "group_size": 3,
            "inputs": [
                { "input": "severity", "value": "high", "source": "grype_db", "record": GHSA,
                  "version": db, "retrieved_at": null, "words": "High, from GHSA-hrxh-6v49-42gf" },
                { "input": "exploited", "value": "2026-12-01", "source": "kev", "record": LISTED,
                  "version": "2026.12.11", "retrieved_at": null,
                  "words": "Actively exploited: in the KEV catalogue since 2026-12-01" },
                { "input": "epss", "value": "0.50", "source": "epss", "record": LISTED,
                  "version": "2026-12-11", "retrieved_at": null,
                  "words": "EPSS 0.50 for CVE-2026-0042" },
            ],
            "words": format!("1 of 3 in High. {RULE}"),
        })
    );

    // Not rated, not listed and not scored: each input says so, with the snapshot that was read.
    let unrated = item(&listed, UNRATED)?;
    let found = detail(&server, &auditor, &unrated)?;
    assert_eq!(found["order"]["group"], "unrated");
    assert_eq!(
        input_words(&found),
        [
            "No severity in the vulnerability data",
            "Not in the KEV catalogue",
            "No EPSS value for this finding"
        ]
    );
    let versions = [db.as_str(), "2026.12.11", "2026-12-11"];
    for (index, version) in versions.into_iter().enumerate() {
        let input = &found["order"]["inputs"][index];
        assert_eq!(input["version"], version, "{input}");
        assert!(input["retrieved_at"].is_string(), "{input}");
        assert!(
            input.get("value").is_none() && input.get("record").is_none(),
            "{input}"
        );
    }
    // The ID as the list made it before this story, from the JSON of the key.
    let key = json!([UNRATED, "npm", "q\"uo\\te-\u{e9}", "1.0.0"]).to_string();
    let digest = hex::encode(&Sha256::digest(key)[..16]);
    assert_eq!(unrated["id"], digest.as_str());

    // OSV findings: the severity is as of the OSV snapshot of its record, never another's or the Grype
    // DB's; without a severity, as of the snapshot of the advisory.
    let found = detail(&server, &auditor, &item(&listed, BY_OSV)?)?;
    assert_eq!(found["issue"]["details"]["osv"]["id"], ADVISORY);
    let mut severity = found["order"]["inputs"][0].clone();
    let retrieved = timestamp(&severity["retrieved_at"].take())?.as_microsecond();
    let of_record = "SELECT floor(extract(epoch FROM retrieved_at) * 1000000)::bigint \
        FROM enrichment.snapshots WHERE version = '2026-12-10T08:15:30Z'";
    assert_eq!(retrieved, micros(&mut sql, of_record).await?);
    assert_eq!(
        severity,
        json!({ "input": "severity", "value": "high", "source": "osv", "record": BY_OSV,
            "version": "2026-12-10T08:15:30Z", "retrieved_at": null,
            "words": "High, from GHSA-xxxx-yyyy-zzzz" })
    );
    let found = detail(&server, &auditor, &item(&listed, UNRATED_BY_OSV)?)?;
    let mut severity = found["order"]["inputs"][0].clone();
    let retrieved = timestamp(&severity["retrieved_at"].take())?.as_microsecond();
    let of_advisory = "SELECT floor(extract(epoch FROM retrieved_at) * 1000000)::bigint \
        FROM enrichment.snapshots WHERE version = '2026-12-12T08:15:30Z'";
    assert_eq!(retrieved, micros(&mut sql, of_advisory).await?);
    assert_eq!(
        severity,
        json!({ "input": "severity", "source": "osv", "version": "2026-12-12T08:15:30Z",
            "retrieved_at": null, "words": "No severity in the open source advisory" })
    );

    // Not an ID, no such issue, and an issue that is gone.
    let gone = unrated["id"].as_str().ok_or("no id")?;
    resolve(&mut sql, 1, UNRATED).await?;
    for id in ["unknown", "%00", "0123456789abcdef0123456789abcdef", gone] {
        let path = format!("/api/v1/findings/{id}");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 404, "{id}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "not_found");
        assert_eq!(message, "No finding in scope has this ID.");
    }
    let path = format!("/api/v1/findings/{gone}");
    assert_eq!(server.send("GET", &path, &[], "")?.status, 401);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_check_time_is_that_of_the_place_checked_longest_ago(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "issuechecked").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(&mut sql, A, "https://registry-a.example", ok).await?;
    // 1 and 2 have the issue, 3 has it out of scope, 4 has only another one.
    let places = [(1, A, false), (2, A, false), (3, A, true), (4, A, false)];
    checked(&mut sql, &db, &places).await?;
    for n in [1, 2, 3] {
        finding(&mut sql, n, &Finding::new(PLAIN, "high")).await?;
    }
    finding(&mut sql, 4, &Finding::new(LISTED, "high")).await?;
    query(
        "UPDATE scan.scans SET evaluated_at = now() - right(artifact_id::text, 1)::int * interval '1 hour'",
    )
    .execute(&mut sql)
    .await?;

    let issue = item(&items(&server, &auditor)?, PLAIN)?;
    let checked_at = timestamp(&detail(&server, &auditor, &issue)?["checked_at"])?;
    let of_second = "SELECT floor(extract(epoch FROM evaluated_at) * 1000000)::bigint FROM scan.scans \
        WHERE artifact_id = '00000000-0000-7000-8000-000000000002'";
    assert_eq!(
        checked_at.as_microsecond(),
        micros(&mut sql, of_second).await?
    );
    Ok(())
}
