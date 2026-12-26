//! Recording a decision: the row and its ledger entry in one transaction, under the chain lock.

use serde_json::json;
use sqlx::AssertSqlSafe;

use super::{
    Error, New, Triage,
    places::{self, Place, Review},
    store::{Decision, aliases, attached, columns, issue},
};
use crate::{auth::Claims, evidence};

/// What became of a decision that was sent.
pub(super) enum Outcome {
    /// The decision and the review state of the issue after it.
    Recorded(Box<Decision>, Review),
    /// No issue in scope has the ID.
    NoIssue,
    /// The software of an `artifact` decision does not have the finding.
    NotAPlace,
    /// Another decision of the scope applies than the one that its author saw; nothing is stored.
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
        let places = places::of(&mut transaction, &issue).await?;
        let software = match new.artifact {
            None => None,
            Some(id) => match places.iter().find(|place| place.id == id) {
                None => return Ok(Outcome::NotAPlace),
                place => place,
            },
        };
        let mut decisions = attached(&mut transaction, &issue.package, &aliases).await?;
        let supersedes = decisions
            .iter()
            .find(|decision| decision.decision_artifact_id == new.artifact)
            .map(|decision| decision.decision_id);
        if new.seen.is_some_and(|seen| seen != supersedes) {
            return Ok(Outcome::Changed);
        }
        let person = evidence::Person::of(author);
        let (status, scope) = (new.status.to_string(), new.scope.to_string());
        let mut payload = json!({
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
        });
        if let Some(Place {
            id,
            name,
            version,
            digest,
        }) = software
        {
            payload["software"] =
                json!({ "id": id, "name": name, "version": version, "digest": digest });
        }
        let fact = evidence::Fact {
            entry_type: "triage.decision_recorded",
            subject: format!("finding:{issue_id}"),
            payload,
            payload_digest: None,
            tool_versions: json!({}),
            actor: &person.actor,
        };
        let entry = evidence::append_superseding(&mut transaction, &fact, supersedes).await?;
        let decision: Decision = sqlx::query_as(AssertSqlSafe(format!(
            "INSERT INTO triage.decisions AS d (id, entry_seq, decided_at, vulnerability_id, \
             package_type, package_name, package_version, scope, status, justification, \
             decided_by, user_name, supersedes, artifact_id) \
             SELECT l.id, l.seq, l.recorded_at, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12 \
             FROM evidence.ledger l WHERE l.id = $1 RETURNING {columns}",
            columns = columns(),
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
        .bind(new.artifact)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        decisions.insert(0, decision.clone());
        let review = Review::of(&places, &decisions);
        Ok(Outcome::Recorded(Box::new(decision), review))
    }
}
