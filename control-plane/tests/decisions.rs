//! Story 5.3 (`test-db` step, served binary): recording a decision, its ledger entry and superseding. What
//! is refused is in `decision_refusals.rs`, which issues a decision covers in `decision_attachment.rs`.

use serde_json::{Value, json};
use sqlx::{PgPool, query, query_scalar, types::Uuid};

use crate::blackbox::{
    Server, TestResult,
    decisions::{LOG4J, detail, issue_id, one_issue, path, recorded, stored},
    findings::{get, served},
};

#[sqlx::test(migrations = false)]
async fn a_decision_is_stored_with_its_ledger_entry(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionstored").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store
        .session_as("analyst", "https://idp.example#ana")
        .await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let reason = "We escape <script> & \"x\"";
    let sent = json!({ "status": "not_affected", "justification": format!(" {reason}\n") });
    let response = server.decide(&analyst, &issue, &sent)?;
    assert_eq!(response.status, 201, "{}", response.body);
    let answer = response.json()?;
    assert_eq!(
        answer["finding"],
        json!({ "triage_status": "not_affected", "places": 1, "mixed": 0, "own_decisions": 0,
            "reviewed": true })
    );
    let decision = answer["decision"].clone();
    let decided_at = decision["decided_at"].as_str().unwrap_or_default();
    assert!(decided_at.ends_with('Z'), "UTC: {decided_at}");
    let id: Uuid = decision["id"].as_str().unwrap_or_default().parse()?;
    assert_eq!(id.get_version_num(), 7);
    assert_eq!(
        decision,
        json!({ "id": id, "status": "not_affected", "justification": reason,
            "scope": "all_places", "vulnerability_id": LOG4J, "author": "analyst-user",
            "decided_at": decision["decided_at"] })
    );

    // The row has the ID, order and time of its entry, and the entry has the full content.
    let rows = stored(&mut sql).await?;
    let ledger = recorded(&mut sql).await?;
    let ([row], [entry]) = (&rows[..], &ledger[..]) else {
        return Err(format!("one row and one entry: {rows:?} {ledger:?}").into());
    };
    assert_eq!((row.id, row.entry_seq), (id, entry.seq));
    assert_eq!(entry.id, id);
    assert_eq!(row.decided_by, "user:https://idp.example#ana");
    assert_eq!(entry.actor, row.decided_by);
    assert_eq!(entry.subject, format!("finding:{issue}"));
    assert_eq!((row.supersedes, entry.supersedes), (None, None));
    let payload: Value = serde_json::from_str(entry.payload.as_deref().unwrap_or_default())?;
    assert_eq!(
        payload,
        json!({ "vulnerability_id": LOG4J, "scope": "all_places", "status": "not_affected",
            "package": { "type": "java-archive", "name": "log4j-core", "version": "2.17.0" },
            "justification": reason, "user_name": "analyst-user" })
    );
    let same_time: bool = query_scalar(
        "SELECT d.decided_at = l.recorded_at AND $1::timestamptz = l.recorded_at \
         FROM triage.decisions d JOIN evidence.ledger l ON l.id = d.id",
    )
    .bind(decision["decided_at"].as_str())
    .fetch_one(&mut sql)
    .await?;
    assert!(same_time, "{decision}");

    // The list and the detail give it as recorded.
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["triage_status"], "not_affected");
    assert_eq!(read["issue"]["decision"], decision);
    assert_eq!(read["decisions"], json!([decision]));
    let list = get(&server, "/api/v1/findings", &auditor)?;
    assert_eq!(list["items"][0]["decision"], decision);

    // A planned fix needs no reason; a blank one is none.
    for body in [
        json!({ "status": "fix_planned" }),
        json!({ "status": "fix_planned", "justification": null, "scope": "all_places" }),
        json!({ "status": "fix_planned", "justification": " \n" }),
    ] {
        let response = server.decide(&analyst, &issue, &body)?;
        assert_eq!(response.status, 201, "{body}: {}", response.body);
        let decision = &response.json()?["decision"];
        assert_eq!(decision.get("justification"), None, "{body}");
    }
    // The longest reason, in characters of more than one byte, reaches the row whole.
    let longest = "é".repeat(4000);
    let body = json!({ "status": "accepted", "justification": longest });
    let response = server.decide(&analyst, &issue, &body)?;
    assert_eq!(response.status, 201, "{}", response.body);
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["decision"]["justification"], *longest);
    let verification = get(&server, "/api/v1/evidence/verification", &auditor)?;
    assert_eq!(verification["status"], "intact", "{verification}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failed_write_leaves_no_ledger_entry(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionfailed").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    // The entry is appended before the row, so a refused row must take it back.
    query("ALTER TABLE triage.decisions ADD CONSTRAINT refused CHECK (status <> 'accepted')")
        .execute(&mut sql)
        .await?;
    let body = json!({ "status": "accepted", "justification": "Known." });
    let response = server.decide(&analyst, &issue, &body)?;
    assert_eq!(response.status, 500, "{}", response.body);
    assert_eq!(response.error()?.0, "internal");
    assert_eq!(recorded(&mut sql).await?, []);

    // The same call without the constraint records it, so the failure was the row's.
    query("ALTER TABLE triage.decisions DROP CONSTRAINT refused")
        .execute(&mut sql)
        .await?;
    server.decided(&analyst, &issue, "accepted")?;
    assert_eq!(recorded(&mut sql).await?.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_new_decision_supersedes_the_last(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionnew").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let (analyst, admin) = (
        store.session_for("analyst").await?,
        store.session_for("admin").await?,
    );
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let first = server.decided(&analyst, &issue, "accepted")?;
    let second = server.decided(&admin, &issue, "mitigated")?;
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["triage_status"], "mitigated");
    assert_eq!(read["issue"]["decision"], second);
    assert_eq!(read["decisions"], json!([second, first]), "newest first");

    let rows = stored(&mut sql).await?;
    let ledger = recorded(&mut sql).await?;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1].supersedes, Some(rows[0].id));
    assert_eq!(ledger[1].supersedes, Some(ledger[0].id));

    // No operation changes or deletes a decision.
    let id = first["id"].as_str().unwrap_or_default();
    for method in ["PUT", "PATCH", "DELETE"] {
        let of_issue = server.json_call(&admin, method, &path(&issue), &json!({}))?;
        assert_eq!(of_issue.status, 405, "{method}: {}", of_issue.body);
        let one = format!("{}/{id}", path(&issue));
        let of_one = server.json_call(&admin, method, &one, &json!({}))?;
        assert_eq!(of_one.status, 404, "{method}: {}", of_one.body);
    }
    assert_eq!(stored(&mut sql).await?, rows);
    Ok(())
}

/// How many decisions are sent at once.
/// NOTE: they wait for each other, so more of them pass the client's read limit over the port-forward.
const AT_ONCE: usize = 4;

/// The statuses of `AT_ONCE` decisions on `issue` sent at the same moment, each with the fields `more`.
fn decide_at_once(
    server: &Server,
    analyst: &str,
    issue: &str,
    more: &Value,
) -> Vec<Result<u16, String>> {
    let start = std::sync::Barrier::new(AT_ONCE);
    std::thread::scope(|scope| {
        let calls: Vec<_> = (0..AT_ONCE)
            .map(|at| {
                let start = &start;
                scope.spawn(move || {
                    let mut body = more.clone();
                    body["status"] = json!("accepted");
                    body["justification"] = json!(format!("{at}"));
                    start.wait();
                    server
                        .decide(analyst, issue, &body)
                        .map(|response| response.status)
                        .map_err(|error| error.to_string())
                })
            })
            .collect();
        calls
            .into_iter()
            .map(|call| call.join().unwrap_or(Err("a call panicked".to_owned())))
            .collect()
    })
}

#[sqlx::test(migrations = false)]
async fn decisions_at_once_form_one_chain(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionrace").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let statuses = decide_at_once(&server, &analyst, &issue, &json!({}));
    assert_eq!(statuses, vec![Ok(201); AT_ONCE]);

    let rows = stored(&mut sql).await?;
    assert_eq!(rows.len(), AT_ONCE);
    let mut before = None;
    for row in &rows {
        assert_eq!(row.supersedes, before, "{rows:?}");
        before = Some(row.id);
    }
    assert_eq!(recorded(&mut sql).await?.len(), AT_ONCE);
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["decision"]["id"], json!(before));
    Ok(())
}

/// DW-208: of people who all saw no decision, one is first; the others are told and store nothing.
#[sqlx::test(migrations = false)]
async fn of_decisions_at_once_that_saw_none_only_the_first_is_stored(
    superuser: PgPool,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionfirst").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let saw_none = json!({ "supersedes": null });
    let mut statuses = decide_at_once(&server, &analyst, &issue, &saw_none);
    statuses.sort();
    assert_eq!(statuses, [Ok(201), Ok(409), Ok(409), Ok(409)]);
    assert_eq!(stored(&mut sql).await?.len(), 1);
    assert_eq!(recorded(&mut sql).await?.len(), 1);
    Ok(())
}
