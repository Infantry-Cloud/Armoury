//! The places of an issue with the review status that applies at each (Story 5.8), and what they give
//! together: the finding-wide status, how many places differ, and whether each one is reviewed.

use std::collections::HashMap;

use armoury_httpapi::models;
use sqlx::{AssertSqlSafe, FromRow, PgConnection};
use uuid::Uuid;

use super::{
    Error, Triage,
    store::{Decision, Issue, aliases, attached, issue},
};
use crate::enrichment::records::IN_SCOPE;

/// The version of artifact `a` as a place names it; NULL when it has neither a version nor a tag.
pub const PLACE_VERSION: &str = "coalesce(a.version, (SELECT min(tag) FROM unnest(a.tags) AS tag))";

/// The status without a decision.
const UNTRIAGED: &str = "untriaged";

/// One piece of software that has the issue.
#[derive(Clone, Debug, FromRow)]
pub(super) struct Place {
    pub id: Uuid,
    pub name: String,
    pub version: Option<String>,
    pub digest: String,
}

/// The review state of an issue over all its places.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Review {
    status: String,
    places: usize,
    mixed: usize,
    own: usize,
    reviewed: bool,
}

/// The places in scope of `issue`, by name and version.
/// ponytail: one answer without pages, at most the fleet; a search parameter is the upgrade.
pub(super) async fn of(sql: &mut PgConnection, issue: &Issue) -> sqlx::Result<Vec<Place>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT a.id, a.repository AS name, {PLACE_VERSION} AS version, a.digest \
         FROM inventory.artifacts a WHERE {IN_SCOPE} AND a.id IN (SELECT f.artifact_id \
         FROM scan.findings f WHERE f.vulnerability_id = $1 AND f.package_type = $2 \
         AND f.package_name = $3 AND f.package_version = $4) ORDER BY 2, 3 NULLS LAST, a.id"
    )))
    .bind(&issue.vulnerability_id)
    .bind(&issue.package.package_type)
    .bind(&issue.package.package_name)
    .bind(&issue.package.package_version)
    .fetch_all(sql)
    .await
}

/// The latest decision of each scope among `decisions`, the newest first; the key None is every place.
fn latest(decisions: &[Decision]) -> HashMap<Option<Uuid>, &Decision> {
    let mut latest = HashMap::new();
    for decision in decisions {
        latest
            .entry(decision.decision_artifact_id)
            .or_insert(decision);
    }
    latest
}

fn status_of(decision: Option<&&Decision>) -> String {
    decision.map_or_else(
        || UNTRIAGED.to_owned(),
        |decision| decision.decision_status.clone(),
    )
}

impl Review {
    /// The state of the issue at `places` with `decisions` attached, the newest first.
    pub(super) fn of(places: &[Place], decisions: &[Decision]) -> Self {
        let latest = latest(decisions);
        let wide = latest.get(&None);
        let status = status_of(wide);
        let own: Vec<&&Decision> = places
            .iter()
            .filter_map(|place| latest.get(&Some(place.id)))
            .collect();
        Self {
            places: places.len(),
            mixed: own
                .iter()
                .filter(|decision| decision.decision_status != status)
                .count(),
            own: own.len(),
            reviewed: wide.is_some() || own.len() == places.len(),
            status,
        }
    }

    pub(super) fn model(self) -> Result<models::FindingReview, Error> {
        let count = |places: usize| i64::try_from(places).unwrap_or(i64::MAX);
        Ok(models::FindingReview::new(
            self.status.parse().map_err(Error::Value)?,
            count(self.places),
            count(self.mixed),
            count(self.own),
            self.reviewed,
        ))
    }
}

impl Triage {
    /// Every place of the issue with this ID, with its status and its own decision; None: no such issue.
    pub(super) async fn places(
        &self,
        issue_id: &str,
    ) -> Result<Option<Vec<models::FindingPlaceReview>>, Error> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await?;
        let Some(issue) = issue(&mut transaction, issue_id).await? else {
            return Ok(None);
        };
        let aliases = aliases(&mut transaction, &issue).await?;
        let decisions = attached(&mut transaction, &issue.package, &aliases).await?;
        let places = of(&mut transaction, &issue).await?;
        transaction.commit().await?;
        let latest = latest(&decisions);
        let wide = latest.get(&None);
        let reviews = places.into_iter().map(|place| {
            let own = latest.get(&Some(place.id));
            let status = status_of(own.or(wide)).parse().map_err(Error::Value)?;
            let mut review =
                models::FindingPlaceReview::new(place.id, place.name, place.digest, status);
            review.version = place.version;
            review.decision = own.map(|own| Decision::clone(own).model()).transpose()?;
            Ok(review)
        });
        reviews.collect::<Result<_, Error>>().map(Some)
    }
}
