//! Triage capability (FR14): how a person handles an issue. Each decision is one insert-only row with
//! its ledger entry; the issue reads compute the current status from these rows at read time. `vendor`
//! holds what vendors say, which never sets a status.

mod api;
mod places;
mod record;
mod store;
mod vendor;
mod vex;

pub use api::take_over;
pub(crate) use places::PLACE_VERSION;
pub(crate) use store::{Applied, Decision, Package, applied, attached, current, decided, subjects};
pub(crate) use vendor::claims as vendor_claims;

use armoury_httpapi::{models, types::Nullable};
use sqlx::PgPool;
use uuid::Uuid;

use crate::blob;

/// The most characters of a justification, as the contract and `triage.decisions` have it.
const JUSTIFICATION_MAX: usize = 4000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("triage store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("a stored decision {0} is not in the contract")]
    Value(String),
    #[error("a stored time {0} is out of range")]
    Time(i64),
    #[error("the software {0} has no known ecosystem or digest")]
    Software(Uuid),
    #[error("writing the VEX document: {0}")]
    Json(#[from] serde_json::Error),
    #[error("storing the vendor's document: {0}")]
    Store(#[from] blob::Error),
    #[error("reading the vendor's document stopped: {0}")]
    Stopped(#[from] tokio::task::JoinError),
}

/// A checked decision, ready to record.
#[derive(Debug, PartialEq, Eq)]
struct New {
    status: models::DecisionStatus,
    justification: Option<String>,
    scope: models::DecisionScope,
    /// The one piece of software that an `artifact` decision covers; None: every place.
    artifact: Option<Uuid>,
    /// The decision of the same scope that the author saw, `Some(None)` for none; None: do not check it.
    seen: Option<Option<Uuid>>,
}

impl New {
    /// The decision of a request body; `Err` holds the reason for the person who sent it.
    fn checked(input: models::TriageDecisionInput) -> Result<Self, String> {
        let justification = input
            .justification
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        match &justification {
            None if input.status != models::DecisionStatus::FixPlanned => {
                return Err(format!(
                    "The status {} needs a justification.",
                    input.status
                ));
            }
            Some(text) if text.chars().count() > JUSTIFICATION_MAX => {
                return Err("The justification has more than 4,000 characters.".to_owned());
            }
            // Postgres text refuses NUL.
            Some(text) if text.contains('\0') => {
                return Err("The justification has a character that cannot be stored.".to_owned());
            }
            _ => {}
        }
        let scope = input.scope.unwrap_or(models::DecisionScope::AllPlaces);
        match (scope, input.artifact_id) {
            (models::DecisionScope::Artifact, None) => {
                return Err("The scope artifact needs the artifact_id of the software.".to_owned());
            }
            (models::DecisionScope::AllPlaces, Some(_)) => {
                return Err("An artifact_id goes with the scope artifact only.".to_owned());
            }
            _ => {}
        }
        Ok(Self {
            status: input.status,
            justification,
            scope,
            artifact: input.artifact_id,
            seen: input.supersedes.map(|seen| match seen {
                Nullable::Present(id) => Some(id),
                Nullable::Null => None,
            }),
        })
    }
}

/// Records decisions and vendors' documents; `main.rs` builds it with the shared pool and object store.
#[derive(Clone, Debug)]
pub struct Triage {
    pool: PgPool,
    /// Holds the original bytes of each vendor's document.
    blob: blob::Store,
}

impl Triage {
    pub fn new(pool: PgPool, blob: blob::Store) -> Self {
        Self { pool, blob }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::DecisionStatus::{Accepted, FixPlanned, Mitigated, NotAffected};

    fn checked(status: models::DecisionStatus, why: Option<&str>) -> Result<New, String> {
        let mut input = models::TriageDecisionInput::new(status);
        input.justification = why.map(str::to_owned);
        New::checked(input)
    }

    #[test]
    fn only_a_planned_fix_needs_no_justification() {
        for why in [None, Some(""), Some(" \n\t")] {
            assert_eq!(checked(FixPlanned, why).unwrap().justification, None);
            for status in [NotAffected, Mitigated, Accepted] {
                assert!(checked(status, why).is_err(), "{status} with {why:?}");
            }
        }
    }

    #[test]
    fn a_justification_keeps_its_text_and_is_measured_in_characters_without_outer_whitespace() {
        let kept = checked(Accepted, Some(" a <b> & \"c\"\n d ")).unwrap();
        assert_eq!(kept.justification.as_deref(), Some("a <b> & \"c\"\n d"));
        let longest = format!(" {} ", "é".repeat(JUSTIFICATION_MAX));
        assert!(checked(Accepted, Some(&longest)).is_ok());
        let above = "é".repeat(JUSTIFICATION_MAX + 1);
        for bad in [above.as_str(), "a\0b"] {
            assert!(checked(FixPlanned, Some(bad)).is_err());
        }
    }
}
