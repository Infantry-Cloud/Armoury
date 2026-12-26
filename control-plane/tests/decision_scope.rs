//! Story 5.8 (`test-db` step, served binary): a decision for one piece of software: how it is stored, that it
//! overrides the finding-wide one there and survives a later one, and which software it stays with.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query, query_scalar, types::Uuid};

use crate::blackbox::{
    Server, TestResult,
    database::sqlstate,
    decisions::{LOG4J, detail, issue_id, recorded, software, stored},
    findings::{Finding, aliased, checked, finding, get, grype_db, place, resolve, served},
    posture::{connection, digest},
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const GHSA: &str = "GHSA-jfh8-c2jp-5v3q";

/// Artifacts 1 to 3, `acme/app-<n>` 1.0, each with the finding `id`; returns the Grype DB version.
async fn fleet(sql: &mut PgConnection, id: &str) -> TestResult<String> {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    for n in 1..=3 {
        added(sql, &db, n, id).await?;
    }
    Ok(db)
}

async fn added(sql: &mut PgConnection, db: &str, n: u32, id: &str) -> TestResult {
    checked(sql, db, &[(n, A, false)]).await?;
    place(sql, n, &format!("acme/app-{n}"), &["1.0"]).await?;
    finding(sql, n, &Finding::new(id, "critical")).await
}

fn places(server: &Server, session: &str, issue: &str) -> TestResult<Value> {
    let path = format!("/api/v1/findings/{issue}/places");
    Ok(get(server, &path, session)?["items"].clone())
}

/// The status at each place, by name.
fn at_each(server: &Server, session: &str, issue: &str) -> TestResult<Vec<String>> {
    let listed = places(server, session, issue)?;
    Ok(listed
        .as_array()
        .into_iter()
        .flatten()
        .map(|place| {
            let status = place["triage_status"].as_str().unwrap_or_default();
            status.to_owned()
        })
        .collect())
}

fn state(status: &str, mixed: u32, own: u32, reviewed: bool) -> Value {
    json!({ "triage_status": status, "places": 3, "mixed": mixed, "own_decisions": own,
        "reviewed": reviewed })
}

/// Asserts that the detail of `issue` has the state that a save answered.
fn reads(server: &Server, session: &str, issue: &str, state: &Value) -> TestResult {
    let read = detail(server, session, issue)?["issue"].clone();
    for field in ["triage_status", "places", "mixed", "own_decisions"] {
        assert_eq!(read[field], state[field], "{field}: {read}");
    }
    assert_eq!(
        read["needs_attention"],
        state["reviewed"] == false,
        "{read}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_decision_for_one_piece_of_software_is_stored_with_it(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "scopestored").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, LOG4J).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let answer = server.decided_for(&analyst, &issue, 2, "not_affected")?;
    let decision = &answer["decision"];
    assert_eq!(
        decision,
        &json!({ "id": decision["id"], "status": "not_affected", "justification": "not_affected in 2",
            "scope": "artifact", "artifact_id": software(2),
            "software": { "name": "acme/app-2", "version": "1.0" },
            "vulnerability_id": LOG4J, "author": "analyst-user", "decided_at": decision["decided_at"] })
    );

    let (rows, ledger) = (stored(&mut sql).await?, recorded(&mut sql).await?);
    let ([row], [entry]) = (&rows[..], &ledger[..]) else {
        return Err(format!("one row and one entry: {rows:?} {ledger:?}").into());
    };
    assert_eq!((row.id, row.entry_seq), (entry.id, entry.seq));
    assert_eq!(row.scope, "artifact");
    assert_eq!(json!(row.artifact_id), software(2));
    assert_eq!(entry.subject, format!("finding:{issue}"));
    let payload: Value = serde_json::from_str(entry.payload.as_deref().unwrap_or_default())?;
    assert_eq!(payload["scope"], "artifact");
    assert_eq!(
        payload["software"],
        json!({ "id": software(2), "name": "acme/app-2", "version": "1.0", "digest": digest(2) })
    );

    // The audit trail names the software as recorded, also after it has another tag.
    place(&mut sql, 2, "acme/app-2", &["2.0"]).await?;
    let path = format!("/api/v1/evidence/entries?subject=finding:{issue}");
    let told = get(&server, &path, &auditor)?["items"][0]["decision"].clone();
    assert_eq!(
        told["software"],
        json!({ "name": "acme/app-2", "version": "1.0" })
    );
    let listed = places(&server, &auditor, &issue)?;
    assert_eq!(listed[1]["decision"]["software"]["version"], "2.0");
    assert_eq!(
        listed[0],
        json!({ "artifact_id": software(1), "name": "acme/app-1", "version": "1.0",
            "digest": digest(1), "triage_status": "untriaged" })
    );

    for id in ["0123456789abcdef0123456789abcdef", "not-an-id"] {
        let path = format!("/api/v1/findings/{id}/places");
        let response = server.with_session("GET", &path, &auditor)?;
        assert_eq!(response.status, 404, "{id}: {}", response.body);
        assert_eq!(response.error()?.0, "not_found");
    }
    let verification = get(&server, "/api/v1/evidence/verification", &auditor)?;
    assert_eq!(verification["status"], "intact", "{verification}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_own_decision_overrides_the_finding_wide_one_and_survives_a_later_one(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "scopeoverride").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, LOG4J).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    let all = |status: &str| -> TestResult<Value> {
        let body = json!({ "status": status, "justification": "Known.", "scope": "all_places" });
        let response = server.decide(&analyst, &issue, &body)?;
        assert_eq!(response.status, 201, "{}", response.body);
        response.json()
    };

    let first = all("accepted")?;
    assert_eq!(first["finding"], state("accepted", 0, 0, true));
    let own = server.decided_for(&analyst, &issue, 2, "not_affected")?;
    assert_eq!(own["finding"], state("accepted", 1, 1, true));
    reads(&server, &auditor, &issue, &own["finding"])?;
    assert_eq!(
        at_each(&server, &auditor, &issue)?,
        ["accepted", "not_affected", "accepted"]
    );
    // The list has the finding under the status of each place, and one software under its own.
    let list = |filters: &str| get(&server, &format!("/api/v1/findings?{filters}"), &auditor);
    for (status, total) in [("accepted", 1), ("not_affected", 1), ("untriaged", 0)] {
        let found = list(&format!("status={status}"))?;
        assert_eq!(found["page"]["total"], total, "{status}");
        assert_eq!(
            found["page"]["counts"]["statuses"][status], total,
            "{status}"
        );
    }
    let of_2 = format!("artifact_id={}", software(2));
    let found = list(&of_2)?;
    assert_eq!(found["items"][0]["artifact_status"], "not_affected");
    assert_eq!(found["items"][0]["triage_status"], "accepted");
    assert_eq!(
        list(&format!("{of_2}&status=accepted"))?["page"]["total"],
        0
    );
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["decision"], first["decision"]);
    assert_eq!(
        read["decisions"],
        json!([own["decision"], first["decision"]])
    );

    let later = all("fix_planned")?;
    assert_eq!(later["finding"], state("fix_planned", 1, 1, true));
    assert_eq!(
        at_each(&server, &auditor, &issue)?,
        ["fix_planned", "not_affected", "fix_planned"]
    );
    // The same status as the finding-wide one: its own, and not another one.
    let same = server.decided_for(&analyst, &issue, 2, "fix_planned")?;
    assert_eq!(same["finding"], state("fix_planned", 0, 1, true));
    reads(&server, &auditor, &issue, &same["finding"])?;
    server.decided_for(&analyst, &issue, 3, "mitigated")?;

    // Each decision supersedes the last one of its own scope, in the row and in the ledger.
    let (rows, ledger) = (stored(&mut sql).await?, recorded(&mut sql).await?);
    let superseded: Vec<_> = rows.iter().map(|row| row.supersedes).collect();
    assert_eq!(
        superseded,
        [None, None, Some(rows[0].id), Some(rows[1].id), None]
    );
    let entries: Vec<_> = ledger.iter().map(|entry| entry.supersedes).collect();
    assert_eq!(entries, superseded);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_finding_waits_until_each_place_has_a_status(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "scopefirst").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, LOG4J).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    for (n, reviewed) in [(1, false), (2, false), (3, true)] {
        let answer = server.decided_for(&analyst, &issue, n, "mitigated")?;
        assert_eq!(answer["finding"], state("untriaged", n, n, reviewed));
        reads(&server, &auditor, &issue, &answer["finding"])?;
    }
    assert_eq!(
        detail(&server, &auditor, &issue)?["issue"].get("decision"),
        None
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn an_own_decision_stays_with_its_software(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "scopestays").await?;
    let mut sql = store.sql().await?;
    let db = fleet(&mut sql, GHSA).await?;
    let analyst = store.session_for("analyst").await?;
    let old = issue_id(&server, &auditor, GHSA)?;
    server.decided_for(&analyst, &old, 2, "not_affected")?;

    // Another key ID with the old one as an alias at another place, as after a DB update.
    for n in 1..=3 {
        resolve(&mut sql, n, GHSA).await?;
        let aliases: &[&str] = if n == 1 { &[GHSA] } else { &[] };
        aliased(&mut sql, n, &Finding::new(LOG4J, "critical"), aliases).await?;
    }
    let issue = issue_id(&server, &auditor, LOG4J)?;
    assert_ne!(issue, old);
    let before = ["untriaged", "not_affected", "untriaged"];
    assert_eq!(at_each(&server, &auditor, &issue)?, before);

    // Software found later has the finding-wide status.
    added(&mut sql, &db, 4, LOG4J).await?;
    assert_eq!(at_each(&server, &auditor, &issue)?[3], "untriaged");
    server.decided(&analyst, &issue, "accepted")?;
    added(&mut sql, &db, 5, LOG4J).await?;
    let now = [
        "accepted",
        "not_affected",
        "accepted",
        "accepted",
        "accepted",
    ];
    assert_eq!(at_each(&server, &auditor, &issue)?, now);

    // Resolved there, or no longer present: it counts nowhere, and its decision stays in History.
    let counted = |places: u32, own: u32| -> TestResult {
        let read = detail(&server, &auditor, &issue)?;
        assert_eq!(read["issue"]["places"], places, "{read}");
        assert_eq!(read["issue"]["mixed"], own, "{read}");
        assert_eq!(read["issue"]["own_decisions"], own, "{read}");
        assert_eq!(read["decisions"].as_array().map(Vec::len), Some(2));
        Ok(())
    };
    counted(5, 1)?;
    resolve(&mut sql, 2, LOG4J).await?;
    counted(4, 0)?;
    finding(&mut sql, 2, &Finding::new(LOG4J, "critical")).await?;
    counted(5, 1)?;
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE id = $1::uuid")
        .bind(software(2))
        .execute(&mut sql)
        .await?;
    counted(4, 0)?;
    let of_gone = get(
        &server,
        &format!("/api/v1/findings?artifact_id={}", software(2)),
        &auditor,
    )?;
    assert_eq!(of_gone["page"]["total"], 0);
    let path = format!("/api/v1/evidence/entries?subject=finding:{issue}");
    assert_eq!(get(&server, &path, &auditor)?["page"]["total"], 2);
    Ok(())
}

/// The database holds the rule by itself, and an owner's correction keeps the software in the history.
#[sqlx::test(migrations = false)]
async fn the_database_ties_the_software_to_the_scope(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "scopechecks").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql, LOG4J).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    server.decided_for(&analyst, &issue, 2, "accepted")?;

    let unknown = software(9);
    for (change, state) in [
        ("artifact_id = NULL".to_owned(), "23514"),
        ("scope = 'all_places'".to_owned(), "23514"),
        ("scope = 'repository'".to_owned(), "23514"),
        (format!("artifact_id = '{unknown}'"), "23503"),
    ] {
        let statement = format!("UPDATE triage.decisions SET {change}");
        assert_eq!(
            sqlstate(&mut sql, &statement).await?.as_deref(),
            Some(state),
            "{change}"
        );
    }
    query("UPDATE triage.decisions SET justification = 'corrected'")
        .execute(&mut sql)
        .await?;
    let kept: Vec<Option<Uuid>> = query_scalar("SELECT artifact_id FROM triage.decisions_history")
        .fetch_all(&mut sql)
        .await?;
    assert_eq!(kept, [Some(software(2).parse()?)]);
    Ok(())
}
