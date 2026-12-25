//! Story 5.5 (`test-db` step, served binary): the audit trail reads: pages that stay whole while entries
//! arrive, the filters, the names, the decisions of a finding, one entry, and no way to write one.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, types::Uuid};

use crate::blackbox::{
    Server, TestResult,
    checkpoints::started,
    database::Store,
    decisions::{issue_id, one_issue},
    evidence::{Entry, append, clear_of_month_change, set_clock},
    findings::{Finding, finding, get, resolve, served},
};

const ENTRIES: &str = "/api/v1/evidence/entries";
const A: &str = "00000000-0000-7000-8000-00000000000a";
const GHSA: &str = "GHSA-jfh8-c2jp-5v3q";
const CVE: &str = "CVE-2021-44228";

fn items(list: &Value) -> Vec<Value> {
    list["items"].as_array().cloned().unwrap_or_default()
}

/// `field` of each entry in list order.
fn each(list: &Value, field: &str) -> Vec<String> {
    items(list)
        .iter()
        .map(|item| item[field].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// One page with a query, as an auditor.
fn list(server: &Server, session: &str, query: &str) -> TestResult<Value> {
    get(server, &format!("{ENTRIES}?{query}"), session)
}

fn refused(server: &Server, session: &str, query: &str) -> TestResult {
    let response = server.with_session("GET", &format!("{ENTRIES}?{query}"), session)?;
    assert_eq!(response.status, 400, "{query}: {}", response.body);
    assert_eq!(response.error()?.0, "invalid_request", "{query}");
    Ok(())
}

/// Appends `entry_type` about `subject` with `payload`.
async fn fact(
    sql: &mut PgConnection,
    entry_type: &str,
    subject: &str,
    payload: Value,
) -> TestResult<Uuid> {
    let entry = Entry {
        entry_type,
        ..Entry::fact(subject, payload)
    };
    Ok(append(sql, &entry).await?)
}

#[sqlx::test(migrations = false)]
async fn pages_hold_every_entry_one_time_while_entries_arrive(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "trailpages").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let base = started(&store, &server).await?;
    let mut app = store.database.application().await?;
    for n in 0..60 {
        fact(
            &mut app,
            "fixture.fact",
            &format!("fixture:{n}"),
            json!({"n": n}),
        )
        .await?;
    }
    let total = base + 60;
    let mut seen: Vec<i64> = Vec::new();
    let mut path = ENTRIES.to_owned();
    for page in 0.. {
        let answer = get(&server, &path, &auditor)?;
        assert_eq!(answer["page"]["total"], total + page, "{path}");
        seen.extend(
            items(&answer)
                .iter()
                .filter_map(|item| item["seq"].as_i64()),
        );
        let Some(cursor) = answer["page"]["next_cursor"].as_str() else {
            break;
        };
        assert_eq!(items(&answer).len(), 25, "a full page, 25 by default");
        path = format!("{ENTRIES}?cursor={cursor}");
        fact(&mut app, "fixture.fact", "fixture:later", json!({})).await?;
    }
    assert_eq!(seen, (1..=total).rev().collect::<Vec<_>>());

    // A tampered ledger can hold one `seq` twice: both rows stay readable, also across a page boundary.
    let mut sql = store.sql().await?;
    query("SET session_replication_role = replica")
        .execute(&mut sql)
        .await?;
    query(
        "INSERT INTO evidence.ledger SELECT seq, gen_random_uuid(), recorded_at + interval '1 microsecond', \
         entry_type, subject, payload, payload_digest, '[1]', actor, supersedes, prev_hash, hash \
         FROM evidence.ledger WHERE subject = 'fixture:30'",
    )
    .execute(&mut sql)
    .await?;
    let mut twins = Vec::new();
    let mut path = format!("{ENTRIES}?subject=fixture:30&limit=1");
    while let Some(row) = items(&get(&server, &path, &auditor)?).first() {
        twins.push(row["seq"].clone());
        let answer = get(&server, &path, &auditor)?;
        let cursor = answer["page"]["next_cursor"].as_str().ok_or("no cursor")?;
        path = format!("{ENTRIES}?subject=fixture:30&limit=1&cursor={cursor}");
    }
    assert_eq!(twins.len(), 2);
    assert_eq!(twins[0], twins[1]);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_filters_apply_together_and_an_odd_request_is_refused(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "trailfilters").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    started(&store, &server).await?;
    let mut sql = store.sql().await?;
    let software = format!("artifact:{A}");
    // Three entries a second apart, on the test clock.
    let base: String = sqlx::query_scalar(
        "SELECT to_char(date_trunc('second', now() AT TIME ZONE 'UTC') + interval '1 minute', \
         'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .fetch_one(&mut sql)
    .await?;
    let mut times = Vec::new();
    for (n, entry_type, subject) in [
        (0, "scan.completed", software.as_str()),
        (1, "sbom.generated", software.as_str()),
        (
            2,
            "scan.completed",
            "artifact:registry.example/app@sha256:1234",
        ),
    ] {
        set_clock(&mut sql, &base, &format!("{n} seconds")).await?;
        fact(&mut sql, entry_type, subject, json!({})).await?;
        let newest = list(&server, &auditor, "limit=1")?;
        times.push(each(&newest, "recorded_at").remove(0));
    }
    for (subject, entry_type) in [
        ("connection:1", "connection.created"),
        ("cluster:1", "cluster.enrolled"),
        ("grype_db:v6.1.10", "feed.grype_db.activated"),
        ("enrichment_snapshot:4", "enrichment.kev.activated"),
        ("feed_bundle:sha256:ab", "feed.bundle.imported"),
        ("signature-policy", "signature.policy.changed"),
        ("finding:0f", "triage.decision_recorded"),
        ("größe:✓", "fixture.fact"),
    ] {
        fact(&mut sql, entry_type, subject, json!({})).await?;
    }
    let total = |query: &str| -> TestResult<i64> {
        let answer = list(&server, &auditor, query)?;
        let total = answer["page"]["total"].as_i64().ok_or("no total")?;
        assert_eq!(items(&answer).len(), usize::try_from(total)?, "{query}");
        Ok(total)
    };
    for (query, expected) in [
        ("entry_type=scan.completed".to_owned(), 2),
        ("entry_type=scan".to_owned(), 0),
        ("subject_kind=software".to_owned(), 3),
        ("subject_kind=finding".to_owned(), 1),
        ("subject_kind=connection".to_owned(), 1),
        ("subject_kind=cluster".to_owned(), 1),
        ("subject_kind=vulnerability_data".to_owned(), 3),
        ("subject_kind=signature_policy".to_owned(), 1),
        // The key and the first checkpoint of the start.
        ("subject_kind=audit_trail".to_owned(), 2),
        ("subject_kind=other".to_owned(), 1),
        (format!("subject={software}"), 2),
        ("subject=gr%C3%B6%C3%9Fe:%E2%9C%93".to_owned(), 1),
        (format!("subject={software}&entry_type=scan.completed"), 1),
        (format!("subject={software}&subject_kind=cluster"), 0),
        // `from` is in and `to` is not.
        (format!("subject_kind=software&from={}", times[1]), 2),
        (format!("subject_kind=software&to={}", times[1]), 1),
        (
            format!("subject_kind=software&from={}&to={}", times[0], times[2]),
            2,
        ),
        (format!("from={0}&to={0}", times[1]), 0),
        ("to=-005000-01-01T00:00:00Z".to_owned(), 0),
    ] {
        assert_eq!(total(&query)?, expected, "{query}");
    }

    let forged = URL_SAFE_NO_PAD.encode(json!({"recorded_us": i64::MAX, "seq": 1}).to_string());
    for query in [
        "cursor=not-a-cursor".to_owned(),
        "cursor=W10".to_owned(),
        format!("cursor={forged}"),
        "limit=0".to_owned(),
        "limit=101".to_owned(),
        "subject_kind=robots".to_owned(),
        "from=yesterday".to_owned(),
        "subject=artifact:%00".to_owned(),
        "entry_type=%00".to_owned(),
        format!("from={}&to={}", times[1], times[0]),
    ] {
        refused(&server, &auditor, &query)?;
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn one_entry_holds_its_content_as_text_and_links_to_what_replaced_it(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "trailentry").await?;
    let mut sql = store.sql().await?;
    let read = |id: Uuid| get(&server, &format!("{ENTRIES}/{id}"), &auditor);
    let large = json!({"count": 12_345_678_901_234_567_890_u64, "note": "größe ✓"});
    let original = fact(&mut sql, "fixture.fact", "fixture:1", large).await?;
    let detail = read(original)?;
    assert_eq!(
        detail["content"],
        "{\n    \"note\": \"größe ✓\",\n    \"count\": 12345678901234567890\n}"
    );
    assert_eq!(detail.get("content_digest"), None);
    assert_eq!(detail["entry"]["superseded_by"], json!([]));

    let mut corrections = Vec::new();
    for n in 0..2 {
        let correction = Entry {
            supersedes: Some(original),
            ..Entry::fact("fixture:1", json!({ "n": n }))
        };
        let id = append(&mut sql, &correction).await?;
        assert_eq!(read(id)?["entry"]["supersedes"], original.to_string());
        corrections.push(id.to_string());
    }
    // One decision can apply to two findings, each with its own newer one.
    assert_eq!(
        read(original)?["entry"]["superseded_by"],
        json!(corrections)
    );

    let digest = format!("sha256:{}", "cd".repeat(32));
    let stored = Entry {
        payload: None,
        payload_digest: Some(&digest),
        ..Entry::fact("fixture:2", json!(null))
    };
    let id = append(&mut sql, &stored).await?;
    let detail = read(id)?;
    assert_eq!(detail["content_digest"], *digest);
    assert_eq!(detail.get("content"), None);

    let unknown = format!("{ENTRIES}/{}", Uuid::now_v7());
    let response = server.with_session("GET", &unknown, &auditor)?;
    assert_eq!(response.status, 404, "{}", response.body);
    assert_eq!(response.error()?.0, "not_found");
    // No operation writes, changes or removes an entry, whatever the role.
    let admin = store.session_for("admin").await?;
    for path in [ENTRIES.to_owned(), format!("{ENTRIES}/{original}")] {
        server.get(&path)?.assert_unauthenticated("no session")?;
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let response = server.json_call(&admin, method, &path, &json!({}))?;
            assert_eq!(response.status, 405, "{method} {path}: {}", response.body);
        }
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_history_of_a_finding_holds_the_decisions_of_an_earlier_id(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "trailhistory").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    // An unrelated decision, which no other history holds.
    let other = issue_id(&server, &auditor, CVE)?;
    server.decided(&analyst, &other, "fix_planned")?;
    finding(&mut sql, 1, &Finding::new(GHSA, "critical")).await?;
    let old = issue_id(&server, &auditor, GHSA)?;
    let first = server.decided(&analyst, &old, "accepted")?;

    // A DB update gives the record another key ID, with the old one as an alias.
    resolve(&mut sql, 1, GHSA).await?;
    let renamed = "CVE-2030-0001";
    finding(&mut sql, 1, &Finding::new(renamed, "critical")).await?;
    query("UPDATE scan.findings SET aliases = aliases || $1 WHERE vulnerability_id = $2")
        .bind(vec![GHSA])
        .bind(renamed)
        .execute(&mut sql)
        .await?;
    let new = issue_id(&server, &auditor, renamed)?;
    let second = server.decided(&analyst, &new, "mitigated")?;

    let history = list(&server, &auditor, &format!("subject=finding:{new}"))?;
    let ids = [&second, &first].map(|decision| decision["id"].as_str().unwrap_or_default());
    assert_eq!(each(&history, "id"), ids, "{history}");
    assert_eq!(history["page"]["total"], 2);
    let [newer, older] = [0, 1].map(|at| history["items"][at].clone());
    assert_eq!(newer["supersedes"], first["id"]);
    assert_eq!(older["superseded_by"], json!([second["id"]]));
    assert_eq!(older["subject"], format!("finding:{old}"));
    assert_eq!(newer["decision"]["status"], "mitigated");
    assert_eq!(newer["decision"]["reason"], "mitigated, as tested");
    assert_eq!(newer["actor"], "analyst-user");
    let name = newer["subject_name"].as_str().unwrap_or_default();
    assert!(name.ends_with(&format!(" · {renamed}")), "{newer}");

    // The earlier ID is no finding in scope any more: only the entries with that exact subject.
    let exact = list(&server, &auditor, &format!("subject=finding:{old}"))?;
    assert_eq!(
        each(&exact, "id"),
        [first["id"].as_str().unwrap_or_default()]
    );
    let odd = list(&server, &auditor, "subject=finding:%27%20OR%201=1")?;
    assert_eq!(odd["page"]["total"], 0);
    Ok(())
}
