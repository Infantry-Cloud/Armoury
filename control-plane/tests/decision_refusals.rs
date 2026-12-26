//! Story 5.3 (`test-db` step, served binary): the decisions that are refused, and that store nothing: a bad
//! body, no such issue, a role below analyst, and any change of a stored decision.

use std::sync::Arc;

use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, PgPool, query, query_scalar};

use crate::blackbox::{
    TestResult,
    auth::COOKIE,
    database::sqlstate,
    decisions::{LOG4J, issue_id, one_issue, path, recorded, software, stored},
    findings::{Finding, checked, finding, served},
    osv::count_becomes,
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
/// The form of an issue ID that no issue has.
const UNKNOWN: &str = "0123456789abcdef0123456789abcdef";
/// `evidence::CHAIN_LOCK`: a decision finds its issue, then waits for this lock.
const CHAIN_LOCK: i64 = 7_311_146_925_001_958_245;
/// Transactions that read `scan.findings` and wait for an advisory lock.
const DECISIONS_AT_THE_LEDGER: &str = "SELECT count(*) FROM pg_locks waits \
     JOIN pg_locks holds USING (pid) JOIN pg_database d ON d.oid = holds.database \
     WHERE d.datname = current_database() AND waits.locktype = 'advisory' AND NOT waits.granted \
     AND holds.relation = 'scan.findings'::regclass";

#[sqlx::test(migrations = false)]
async fn a_bad_decision_stores_nothing(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionbad").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;

    let mut bad = vec![
        json!({}),
        json!({ "justification": "No status." }),
        json!({ "status": "untriaged", "justification": "x" }),
        json!({ "status": "fixed", "justification": "x" }),
        json!({ "status": null, "justification": "x" }),
        json!({ "status": 1, "justification": "x" }),
        json!("accepted"),
        json!([]),
        json!({ "status": "accepted", "justification": "x", "scope": "artifact" }),
        json!({ "status": "accepted", "justification": 7 }),
        json!({ "status": "accepted", "justification": "a".repeat(4001) }),
        json!({ "status": "fix_planned", "justification": "a".repeat(4001) }),
        json!({ "status": "accepted", "justification": "a\u{0}b" }),
        // A decision is permanent, so a field that would be ignored refuses it.
        json!({ "status": "accepted", "justification": "x", "scopes": "artifact" }),
        // Story 5.8: the scope and the software go together.
        json!({ "status": "accepted", "justification": "x", "artifact_id": software(1) }),
        json!({ "status": "accepted", "justification": "x", "scope": "all_places",
            "artifact_id": software(1) }),
        json!({ "status": "accepted", "justification": "x", "scope": "artifact",
            "artifact_id": null }),
        json!({ "status": "accepted", "justification": "x", "scope": "artifact",
            "artifact_id": "x" }),
        json!({ "status": "accepted", "justification": "x", "scope": "repository",
            "artifact_id": software(1) }),
        json!({ "status": "accepted", "justification": "x", "author": "mallory" }),
        json!({ "status": "accepted", "justification": "x", "supersedes": "x" }),
        json!({ "status": "accepted", "justification": "x", "supersedes": 7 }),
    ];
    for status in ["not_affected", "mitigated", "accepted"] {
        bad.push(json!({ "status": status }));
        bad.push(json!({ "status": status, "justification": null }));
        bad.push(json!({ "status": status, "justification": " \t\n" }));
    }
    for body in &bad {
        let response = server.decide(&analyst, &issue, body)?;
        let shown = body.to_string().chars().take(80).collect::<String>();
        assert_eq!(response.status, 422, "{shown}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_decision", "{shown}");
    }

    let valid = json!({ "status": "accepted", "justification": "Known." }).to_string();
    let cookie = format!("{COOKIE}={analyst}");
    for (content_type, body, status, code) in [
        ("application/json", &valid[..20], 400, "invalid_request"),
        ("application/json", "", 400, "invalid_request"),
        ("text/plain", valid.as_str(), 415, "unsupported_media_type"),
        (
            "application/x-www-form-urlencoded",
            "status=fix_planned",
            415,
            "unsupported_media_type",
        ),
    ] {
        let headers = [("Cookie", cookie.as_str()), ("Content-Type", content_type)];
        let response = server.send("POST", &path(&issue), &headers, body)?;
        assert_eq!(response.status, status, "{body}: {}", response.body);
        assert_eq!(response.error()?.0, code, "{body}");
    }

    for id in [UNKNOWN, "not-an-id", "%00", "%FF", &issue.to_uppercase()] {
        let response = server.send(
            "POST",
            &path(id),
            &[("Cookie", &cookie), ("Content-Type", "application/json")],
            &valid,
        )?;
        assert_eq!(response.status, 404, "{id}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "not_found", "{id}");
        assert_eq!(message, "No finding in scope has this ID.", "{id}");
    }
    // An issue that no software in scope has any more is not an issue.
    query("UPDATE inventory.artifacts SET removed_at = now()")
        .execute(&mut sql)
        .await?;
    let response = server.decide(&analyst, &issue, &json!({ "status": "fix_planned" }))?;
    assert_eq!(response.status, 404, "{}", response.body);
    query("UPDATE inventory.artifacts SET removed_at = NULL")
        .execute(&mut sql)
        .await?;
    query("DELETE FROM scan.findings").execute(&mut sql).await?;
    let response = server.decide(&analyst, &issue, &json!({ "status": "fix_planned" }))?;
    assert_eq!(response.status, 404, "{}", response.body);

    assert_eq!(stored(&mut sql).await?, []);
    assert_eq!(recorded(&mut sql).await?, []);
    Ok(())
}

/// DW-208: `supersedes` names the decision that the author saw; null is none, absent is no check.
#[sqlx::test(migrations = false)]
async fn a_decision_on_a_changed_issue_stores_nothing(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionchanged").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    let saw = |seen: Value| json!({ "status": "fix_planned", "supersedes": seen });

    let refused = |seen: Value| -> TestResult {
        let response = server.decide(&analyst, &issue, &saw(seen))?;
        assert_eq!(response.status, 409, "{}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "decision_changed");
        assert_eq!(
            message,
            "Another decision applies to this finding now. Nothing was recorded."
        );
        Ok(())
    };
    // No decision yet: only null is what applies.
    refused(json!(A))?;
    let first = server.decide(&analyst, &issue, &saw(Value::Null))?;
    assert_eq!(first.status, 201, "{}", first.body);
    let first = first.json()?["decision"]["id"].clone();

    refused(Value::Null)?;
    refused(json!(A))?;
    assert_eq!(stored(&mut sql).await?.len(), 1);
    assert_eq!(recorded(&mut sql).await?.len(), 1);

    let second = server.decide(&analyst, &issue, &saw(first.clone()))?;
    assert_eq!(second.status, 201, "{}", second.body);
    // The earlier decision is still attached, but no longer the one that applies.
    refused(first.clone())?;
    server.decided(&analyst, &issue, "accepted")?;

    let rows = stored(&mut sql).await?;
    let superseded: Vec<_> = rows.iter().map(|row| row.supersedes).collect();
    assert_eq!(superseded, [None, Some(rows[0].id), Some(rows[1].id)]);
    assert_eq!(json!(rows[0].id), first);
    assert_eq!(recorded(&mut sql).await?.len(), 3);
    Ok(())
}

/// Story 5.8: the software of a decision must have the finding, and it must be in scope.
#[sqlx::test(migrations = false)]
async fn software_without_the_finding_gets_no_decision(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionplace").await?;
    let mut sql = store.sql().await?;
    two_places(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE id = $1::uuid")
        .bind(software(2))
        .execute(&mut sql)
        .await?;
    // 2 is no longer present, 3 has no finding and 9 does not exist.
    for n in [2, 3, 9] {
        let body =
            json!({ "status": "fix_planned", "scope": "artifact", "artifact_id": software(n) });
        let response = server.decide(&analyst, &issue, &body)?;
        assert_eq!(response.status, 422, "{n}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "invalid_decision");
        assert_eq!(message, "This software does not have the finding now.");
    }
    assert_eq!(stored(&mut sql).await?, []);
    assert_eq!(recorded(&mut sql).await?, []);
    Ok(())
}

/// Story 5.8: a decision of the other scope is no change; one of the same scope is.
#[sqlx::test(migrations = false)]
async fn a_changed_decision_is_one_of_the_same_scope(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionscopes").await?;
    let mut sql = store.sql().await?;
    two_places(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    let send = |n: Option<u32>, seen: Value| {
        let mut body = json!({ "status": "fix_planned", "supersedes": seen });
        if let Some(n) = n {
            body["scope"] = json!("artifact");
            body["artifact_id"] = json!(software(n));
        }
        server.decide(&analyst, &issue, &body)
    };
    let mut kept = Vec::new();
    for n in [None, Some(1), Some(2)] {
        let first = send(n, Value::Null)?;
        assert_eq!(first.status, 201, "{n:?}: {}", first.body);
        kept.push(first.json()?["decision"]["id"].clone());
    }
    let [wide, one, two] = &kept[..] else {
        return Err("three decisions".into());
    };
    for (n, seen) in [
        (None, one),
        (Some(1), wide),
        (Some(1), two),
        (Some(2), &Value::Null),
    ] {
        let response = send(n, seen.clone())?;
        assert_eq!(response.status, 409, "{n:?}: {}", response.body);
        assert_eq!(response.error()?.0, "decision_changed");
    }
    assert_eq!(stored(&mut sql).await?.len(), 3);
    assert_eq!(recorded(&mut sql).await?.len(), 3);
    assert_eq!(send(Some(1), one.clone())?.status, 201);
    Ok(())
}

/// `one_issue` also in artifact 2, and artifact 3 without it.
async fn two_places(sql: &mut PgConnection) -> TestResult {
    one_issue(sql).await?;
    let db: String = query_scalar("SELECT version FROM feeds.grype_databases")
        .fetch_one(&mut *sql)
        .await?;
    checked(sql, &db, &[(2, A, false), (3, A, false)]).await?;
    let log4j = Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        ..Finding::new(LOG4J, "critical")
    };
    finding(sql, 2, &log4j).await
}

/// A scan can resolve the issue while its decision waits behind other ledger writers.
#[sqlx::test(migrations = false)]
async fn an_issue_that_goes_while_the_decision_waits_gets_none(superuser: PgPool) -> TestResult {
    let body = json!({ "status": "fix_planned" });
    gone_while_waiting(superuser, "decisiongone", None, body, 404).await
}

/// Story 5.8: the finding stays at another place, and goes at the software of the decision.
#[sqlx::test(migrations = false)]
async fn software_that_goes_while_its_decision_waits_gets_none(superuser: PgPool) -> TestResult {
    let body = json!({ "status": "fix_planned", "scope": "artifact", "artifact_id": software(2) });
    gone_while_waiting(superuser, "decisionleft", Some(2), body, 422).await
}

/// Sends `body` behind another ledger writer; the findings of artifact `goes` (all without one) are
/// resolved before it can go on, and the answer is `expected`.
async fn gone_while_waiting(
    superuser: PgPool,
    label: &str,
    goes: Option<u32>,
    body: Value,
    expected: u16,
) -> TestResult {
    let (store, server, auditor) = served(&superuser, label).await?;
    let mut sql = store.sql().await?;
    two_places(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    server.decided(&analyst, &issue, "accepted")?;

    let mut holder = store.sql().await?;
    let mut chain = holder.begin().await?;
    query("SELECT pg_advisory_xact_lock($1)")
        .bind(CHAIN_LOCK)
        .execute(&mut *chain)
        .await?;
    let server = Arc::new(server);
    let call = {
        let (server, issue) = (Arc::clone(&server), issue.clone());
        std::thread::spawn(move || {
            server
                .decide(&analyst, &issue, &body)
                .map(|response| response.status)
                .map_err(|error| error.to_string())
        })
    };
    assert!(
        count_becomes(&mut sql, DECISIONS_AT_THE_LEDGER, 1).await?,
        "{}",
        server.log()
    );
    query("DELETE FROM scan.findings WHERE $1::uuid IS NULL OR artifact_id = $1::uuid")
        .bind(goes.map(software))
        .execute(&mut sql)
        .await?;
    chain.commit().await?;
    let status = call.join().map_err(|_| "the call panicked")??;
    assert_eq!(status, expected);
    assert_eq!(stored(&mut sql).await?.len(), 1);
    assert_eq!(recorded(&mut sql).await?.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_application_cannot_change_a_decision(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionrights").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    server.decided(&analyst, &issue, "accepted")?;
    let before = stored(&mut sql).await?;

    let mut app = store.database.application().await?;
    assert_eq!(stored(&mut app).await?, before, "it reads them");
    for statement in [
        "UPDATE triage.decisions SET status = 'mitigated'",
        "DELETE FROM triage.decisions",
        "TRUNCATE triage.decisions",
        "DELETE FROM triage.decisions_history",
    ] {
        assert_eq!(
            sqlstate(&mut app, statement).await?.as_deref(),
            Some("42501"),
            "{statement}"
        );
    }
    for (privilege, expected) in [
        ("SELECT", true),
        ("INSERT", true),
        ("UPDATE", false),
        ("DELETE", false),
        ("TRUNCATE", false),
    ] {
        let held: bool = query_scalar("SELECT has_table_privilege('triage.decisions', $1)")
            .bind(privilege)
            .fetch_one(&mut app)
            .await?;
        assert_eq!(held, expected, "{privilege}");
    }
    assert_eq!(stored(&mut sql).await?, before);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn only_an_analyst_or_admin_records_a_decision(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionroles").await?;
    let mut sql = store.sql().await?;
    one_issue(&mut sql).await?;
    let issue = issue_id(&server, &auditor, LOG4J)?;
    let body = json!({ "status": "accepted", "justification": "Known." });

    let refused = server.decide(&auditor, &issue, &body)?;
    assert_eq!(refused.status, 403, "{}", refused.body);
    assert_eq!(refused.error()?.0, "forbidden");
    let json_type = [("Content-Type", "application/json")];
    server
        .send("POST", &path(&issue), &json_type, &body.to_string())?
        .assert_unauthenticated("no session")?;
    assert_eq!(stored(&mut sql).await?, []);
    assert_eq!(recorded(&mut sql).await?, []);

    for role in ["analyst", "admin"] {
        let session = store.session_for(role).await?;
        let decision = server.decided(&session, &issue, "accepted")?;
        assert_eq!(decision["author"], format!("{role}-user"));
    }
    Ok(())
}
