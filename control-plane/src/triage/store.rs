//! The decisions in SQL: recording one with its ledger entry, and which decisions apply to an issue.

use armoury_httpapi::models;
use serde_json::json;
use sqlx::{AssertSqlSafe, FromRow, PgConnection, Row as _, postgres::PgRow};
use uuid::Uuid;

use super::{Error, New, Triage};
use crate::{auth::Claims, enrichment::records::IN_SCOPE, evidence, posture::issue_id};

/// A decision `d` as `Decision` reads it.
pub(super) const COLUMNS: &str = "d.id AS decision_id, d.status AS decision_status, \
     d.justification AS decision_justification, d.scope AS decision_scope, \
     d.vulnerability_id AS decision_vulnerability_id, d.user_name AS decision_author, \
     floor(extract(epoch FROM d.decided_at) * 1000000)::bigint AS decision_us";

/// One stored decision, as `COLUMNS` reads it.
#[derive(Debug, FromRow)]
pub struct Decision {
    decision_id: Uuid,
    decision_status: String,
    decision_justification: Option<String>,
    decision_scope: String,
    decision_vulnerability_id: String,
    decision_author: String,
    decision_us: i64,
}

impl Decision {
    pub fn model(self) -> Result<models::TriageDecision, Error> {
        let decided_at = jiff::Timestamp::from_microsecond(self.decision_us)
            .map_err(|_| Error::Time(self.decision_us))?;
        let mut decision = models::TriageDecision::new(
            self.decision_id,
            self.decision_status.parse().map_err(Error::Value)?,
            self.decision_scope.parse().map_err(Error::Value)?,
            self.decision_vulnerability_id,
            self.decision_author,
            decided_at,
        );
        decision.justification = self.decision_justification;
        Ok(decision)
    }
}

/// The decision that applies to an issue, from the columns of `current`; None: not reviewed yet.
#[derive(Debug)]
pub struct Applied(pub Option<Decision>);

impl FromRow<'_, PgRow> for Applied {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self(
            match row.try_get::<Option<Uuid>, _>("decision_id")? {
                Some(_) => Some(Decision::from_row(row)?),
                None => None,
            },
        ))
    }
}

/// The package version of an issue.
#[derive(Debug, FromRow)]
pub struct Package {
    pub package_type: String,
    pub package_name: String,
    pub package_version: String,
}

/// The CTE `decided`: the ID and status of the decision that applies to each issue, by the issue's key.
/// It attaches to every issue of its package with its vulnerability ID as an alias of any place in scope.
pub fn decided() -> String {
    let key = "f.vulnerability_id, f.package_type, f.package_name, f.package_version";
    format!(
        "decided AS (SELECT DISTINCT ON ({key}) {key}, d.status, \
         d.id AS decision_id FROM triage.decisions d \
         JOIN scan.findings f ON f.aliases @> ARRAY[d.vulnerability_id] \
         AND f.package_type = d.package_type AND f.package_name = d.package_name \
         AND f.package_version = d.package_version \
         JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {IN_SCOPE} ORDER BY {key}, d.entry_seq DESC)"
    )
}

/// The decision that applies to the issue `issue`, whose aliases of every place are `aliases`.
pub fn current(issue: &str, aliases: &str) -> String {
    format!(
        "SELECT {COLUMNS} FROM triage.decisions d WHERE d.vulnerability_id = ANY ({aliases}) \
         AND d.package_type = {issue}.package_type AND d.package_name = {issue}.package_name \
         AND d.package_version = {issue}.package_version ORDER BY d.entry_seq DESC LIMIT 1"
    )
}

/// Every decision on the issue of `package` with `aliases` (those of every place), the newest first.
pub async fn attached(
    sql: &mut PgConnection,
    package: &Package,
    aliases: &[String],
) -> sqlx::Result<Vec<Decision>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM triage.decisions d WHERE d.vulnerability_id = ANY ($1) \
         AND d.package_type = $2 AND d.package_name = $3 AND d.package_version = $4 \
         ORDER BY d.entry_seq DESC"
    )))
    .bind(aliases)
    .bind(&package.package_type)
    .bind(&package.package_name)
    .bind(&package.package_version)
    .fetch_all(sql)
    .await
}

/// The key of an issue in scope.
#[derive(FromRow)]
struct Issue {
    vulnerability_id: String,
    #[sqlx(flatten)]
    package: Package,
}

/// What became of a decision that was sent.
pub(super) enum Outcome {
    Recorded(Decision),
    /// No issue in scope has the ID.
    NoIssue,
    /// Another decision applies than the one that its author saw; nothing is stored.
    Changed,
}

impl Triage {
    /// Records `new` on the issue with this ID, with its ledger entry, in one transaction.
    pub(super) async fn record(
        &self,
        issue_id: &str,
        new: &New,
        author: &Claims,
    ) -> Result<Outcome, Error> {
        let mut transaction = self.pool.begin().await?;
        // NOTE: before the chain lock, as it hashes the key of every finding in scope.
        let Some(issue) = issue(&mut transaction, issue_id).await? else {
            return Ok(Outcome::NoIssue);
        };
        // From here decisions run one at a time, so each one supersedes the one before it.
        evidence::hold_chain(&mut transaction).await?;
        let aliases = aliases(&mut transaction, &issue).await?;
        // A scan resolved the issue while this decision waited for the lock.
        if aliases.is_empty() {
            return Ok(Outcome::NoIssue);
        }
        let supersedes = attached(&mut transaction, &issue.package, &aliases)
            .await?
            .first()
            .map(|decision| decision.decision_id);
        if new.seen.is_some_and(|seen| seen != supersedes) {
            return Ok(Outcome::Changed);
        }
        let person = evidence::Person::of(author);
        let (status, scope) = (new.status.to_string(), new.scope.to_string());
        let fact = evidence::Fact {
            entry_type: "triage.decision_recorded",
            subject: format!("finding:{issue_id}"),
            payload: json!({
                "vulnerability_id": issue.vulnerability_id,
                "package": {
                    "type": issue.package.package_type,
                    "name": issue.package.package_name,
                    "version": issue.package.package_version,
                },
                "scope": scope,
                "status": status,
                "justification": new.justification,
                "user_name": person.name,
            }),
            payload_digest: None,
            tool_versions: json!({}),
            actor: &person.actor,
        };
        let entry = evidence::append_superseding(&mut transaction, &fact, supersedes).await?;
        let decision = sqlx::query_as(AssertSqlSafe(format!(
            "INSERT INTO triage.decisions AS d (id, entry_seq, decided_at, vulnerability_id, \
             package_type, package_name, package_version, scope, status, justification, \
             decided_by, user_name, supersedes) \
             SELECT l.id, l.seq, l.recorded_at, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11 \
             FROM evidence.ledger l WHERE l.id = $1 RETURNING {COLUMNS}"
        )))
        .bind(entry)
        .bind(&issue.vulnerability_id)
        .bind(&issue.package.package_type)
        .bind(&issue.package.package_name)
        .bind(&issue.package.package_version)
        .bind(&scope)
        .bind(&status)
        .bind(&new.justification)
        .bind(&person.actor)
        .bind(&person.name)
        .bind(supersedes)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(Outcome::Recorded(decision))
    }
}

/// The ledger subjects of the decisions that apply to the issue in scope with this ID; none without one.
/// A decision made under an earlier key ID has the subject of that ID.
pub async fn subjects(sql: &mut PgConnection, issue_id: &str) -> sqlx::Result<Vec<String>> {
    let Some(issue) = issue(&mut *sql, issue_id).await? else {
        return Ok(Vec::new());
    };
    let aliases = aliases(&mut *sql, &issue).await?;
    let entries: Vec<Uuid> = attached(&mut *sql, &issue.package, &aliases)
        .await?
        .into_iter()
        .map(|decision| decision.decision_id)
        .collect();
    sqlx::query_scalar("SELECT DISTINCT subject FROM evidence.ledger WHERE id = ANY ($1)")
        .bind(entries)
        .fetch_all(sql)
        .await
}

/// The issue in scope with this ID: the ID is a hash of the key, so it compares each finding's.
async fn issue(sql: &mut PgConnection, id: &str) -> sqlx::Result<Option<Issue>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT f.vulnerability_id, f.package_type, f.package_name, f.package_version \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {IN_SCOPE} AND {} = $1 LIMIT 1",
        issue_id("f")
    )))
    .bind(id)
    .fetch_optional(sql)
    .await
}

/// Every alias of every place in scope of `issue`.
async fn aliases(sql: &mut PgConnection, issue: &Issue) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT DISTINCT alias FROM scan.findings f \
         JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {IN_SCOPE} \
         AND f.vulnerability_id = $1 AND f.package_type = $2 AND f.package_name = $3 \
         AND f.package_version = $4"
    )))
    .bind(&issue.vulnerability_id)
    .bind(&issue.package.package_type)
    .bind(&issue.package.package_name)
    .bind(&issue.package.package_version)
    .fetch_all(sql)
    .await
}
