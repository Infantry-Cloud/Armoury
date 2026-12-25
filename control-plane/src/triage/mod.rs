//! Triage capability (FR14): how a person handles an issue. Each decision is one insert-only row with
//! its ledger entry; the issue reads compute the current status from these rows at read time.

mod api;
mod store;
mod vex;

pub use api::take_over;
pub(crate) use store::{Applied, Decision, Package, attached, current, decided, subjects};

use armoury_httpapi::{models, types::Nullable};
use sqlx::PgPool;
use uuid::Uuid;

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
}

/// A checked decision, ready to record.
#[derive(Debug, PartialEq, Eq)]
struct New {
    status: models::DecisionStatus,
    justification: Option<String>,
    scope: models::DecisionScope,
    /// The decision that the author saw on the issue, `Some(None)` for none; None: do not check it.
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
        Ok(Self {
            status: input.status,
            justification,
            scope: input.scope.unwrap_or(models::DecisionScope::AllPlaces),
            seen: input.supersedes.map(|seen| match seen {
                Nullable::Present(id) => Some(id),
                Nullable::Null => None,
            }),
        })
    }
}

/// Records decisions; `main.rs` builds it with the shared pool.
#[derive(Clone, Debug)]
pub struct Triage {
    pool: PgPool,
}

impl Triage {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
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
