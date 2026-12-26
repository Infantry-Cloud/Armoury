//! Story 5.3 helpers: a fleet of one issue, a decision sent as a role (for every place or for one piece of
//! software, Story 5.8), the ID of the only issue with a key ID, an issue's detail, the stored rows and
//! the ledger entries.

use serde_json::{Value, json};
use sqlx::{PgConnection, query_as, types::Uuid};

use super::{
    Response, Server, TestResult,
    evidence::{Stored, assert_one_chain, entries},
    findings::{Finding, checked, finding, get, grype_db},
    posture::connection,
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const ENTRY: &str = "triage.decision_recorded";
pub const LOG4J: &str = "CVE-2021-44228";

/// One row of `triage.decisions`.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Row {
    pub id: Uuid,
    pub entry_seq: i64,
    pub vulnerability_id: String,
    pub status: String,
    pub justification: Option<String>,
    pub decided_by: String,
    pub user_name: String,
    pub supersedes: Option<Uuid>,
    pub scope: String,
    pub artifact_id: Option<Uuid>,
}

/// One critical issue, log4j-core 2.17.0, in one artifact.
pub async fn one_issue(sql: &mut PgConnection) -> TestResult {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    checked(sql, &db, &[(1, A, false)]).await?;
    let log4j = Finding {
        name: "log4j-core",
        version: "2.17.0",
        package_type: "java-archive",
        ..Finding::new(LOG4J, "critical")
    };
    finding(sql, 1, &log4j).await
}

/// The ledger entries of decisions, in order.
pub async fn recorded(sql: &mut PgConnection) -> TestResult<Vec<Stored>> {
    let mut all = entries(sql).await?;
    assert_one_chain(&all);
    all.retain(|entry| entry.entry_type == ENTRY);
    Ok(all)
}

/// Every stored decision in ledger order.
pub async fn stored(sql: &mut PgConnection) -> sqlx::Result<Vec<Row>> {
    query_as(
        "SELECT id, entry_seq, vulnerability_id, status, justification, decided_by, user_name, \
         supersedes, scope, artifact_id FROM triage.decisions ORDER BY entry_seq",
    )
    .fetch_all(sql)
    .await
}

/// The ID of artifact `n`.
pub fn software(n: u32) -> String {
    format!("00000000-0000-7000-8000-{n:012}")
}

pub fn path(issue: &str) -> String {
    format!("/api/v1/findings/{issue}/decisions")
}

/// The ID of the one listed issue whose key ID is `vulnerability_id`.
pub fn issue_id(server: &Server, session: &str, vulnerability_id: &str) -> TestResult<String> {
    let list = get(server, "/api/v1/findings?limit=100", session)?;
    let ids: Vec<&str> = list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["vulnerability_id"] == vulnerability_id)
        .filter_map(|item| item["id"].as_str())
        .collect();
    match ids[..] {
        [id] => Ok(id.to_owned()),
        _ => Err(format!("{} issues have {vulnerability_id}: {list}", ids.len()).into()),
    }
}

/// `GET /api/v1/findings/{id}`.
pub fn detail(server: &Server, session: &str, issue: &str) -> TestResult<Value> {
    get(server, &format!("/api/v1/findings/{issue}"), session)
}

impl Server {
    /// `POST` of a decision body on `issue`.
    pub fn decide(&self, session: &str, issue: &str, body: &Value) -> TestResult<Response> {
        self.json_call(session, "POST", &path(issue), body)
    }

    /// Records `status` with a reason on `issue` and gives the decision.
    pub fn decided(&self, session: &str, issue: &str, status: &str) -> TestResult<Value> {
        let body = json!({ "status": status, "justification": format!("{status}, as tested") });
        let response = self.decide(session, issue, &body)?;
        assert_eq!(response.status, 201, "{status}: {}", response.body);
        Ok(response.json()?["decision"].clone())
    }

    /// Records `status` on `issue` for artifact `n` only and gives the whole answer.
    pub fn decided_for(
        &self,
        session: &str,
        issue: &str,
        n: u32,
        status: &str,
    ) -> TestResult<Value> {
        let body = json!({ "status": status, "justification": format!("{status} in {n}"),
            "scope": "artifact", "artifact_id": software(n) });
        let response = self.decide(session, issue, &body)?;
        assert_eq!(response.status, 201, "{status} in {n}: {}", response.body);
        response.json()
    }
}
