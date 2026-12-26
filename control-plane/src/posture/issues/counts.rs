//! The counts of the issues list (ARCH38, N9): fleet-wide, and beside the filters. Issues, not places.

use armoury_httpapi::models;
use sqlx::{FromRow, Row as _, postgres::PgRow};

use super::store::{GROUP, KIND, SEARCH, STATUS, here};

/// The groups by rank and the statuses, as the columns of `listed` and the API name them.
const GROUPS: [&str; 7] = [
    "licence",
    "critical",
    "high",
    "medium",
    "low",
    "negligible",
    "unrated",
];
const STATUSES: [&str; 5] = [
    "untriaged",
    "not_affected",
    "mitigated",
    "accepted",
    "fix_planned",
];

#[derive(Debug)]
pub struct Counts {
    /// The list with every filter.
    pub total: i64,
    pub fleet: models::FindingCounts,
    pub matching: models::MatchingCounts,
}

/// Counts the relation `listed` in one pass; each matching count leaves out its own filter.
pub fn select() -> String {
    let count = |name: String, test: String| format!("count(*) FILTER (WHERE {test}) AS {name}");
    let mut columns = vec![
        "count(*) AS open".to_owned(),
        count("exploited".to_owned(), "kev AND rank = 1".to_owned()),
        count("reviewed".to_owned(), "NOT untriaged".to_owned()),
        count("fleet_decided".to_owned(), "has_decision".to_owned()),
        count(
            "matching_decided".to_owned(),
            format!(
                "searched AND of_kind AND {}",
                here("artifact_status <> 'untriaged'", "has_decision")
            ),
        ),
        count("attention".to_owned(), "needs_attention".to_owned()),
        count("kind_all".to_owned(), "searched".to_owned()),
        count(
            "kind_vulnerability".to_owned(),
            "searched AND kind = 'vulnerability'".to_owned(),
        ),
        count(
            "kind_licence".to_owned(),
            "searched AND kind <> 'vulnerability'".to_owned(),
        ),
        count(
            "total".to_owned(),
            "searched AND of_kind AND in_status AND in_group".to_owned(),
        ),
    ];
    for (rank, group) in GROUPS.iter().enumerate() {
        columns.push(count(format!("fleet_{group}"), format!("rank = {rank}")));
        columns.push(count(
            format!("matching_{group}"),
            format!("searched AND of_kind AND in_status AND rank = {rank}"),
        ));
    }
    for status in STATUSES {
        columns.push(count(format!("fleet_{status}"), status.to_owned()));
        columns.push(count(
            format!("matching_{status}"),
            format!(
                "searched AND of_kind AND {}",
                here(&format!("artifact_status = '{status}'"), status)
            ),
        ));
    }
    format!(
        "SELECT {} FROM (SELECT *, {SEARCH} AS searched, {KIND} AS of_kind, {STATUS} AS in_status, \
         {GROUP} AS in_group FROM listed) counted",
        columns.join(", ")
    )
}

fn groups(row: &PgRow, over: &str) -> Result<models::SeverityGroupCounts, sqlx::Error> {
    let count = |group: &str| row.try_get(format!("{over}_{group}").as_str());
    Ok(models::SeverityGroupCounts::new(
        count("licence")?,
        count("critical")?,
        count("high")?,
        count("medium")?,
        count("low")?,
        count("negligible")?,
        count("unrated")?,
    ))
}

fn statuses(row: &PgRow, over: &str) -> Result<models::TriageStatusCounts, sqlx::Error> {
    let count = |status: &str| row.try_get(format!("{over}_{status}").as_str());
    Ok(models::TriageStatusCounts::new(
        count("untriaged")?,
        count("not_affected")?,
        count("mitigated")?,
        count("accepted")?,
        count("fix_planned")?,
    ))
}

impl FromRow<'_, PgRow> for Counts {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            total: row.try_get("total")?,
            fleet: models::FindingCounts::new(
                groups(row, "fleet")?,
                row.try_get("exploited")?,
                statuses(row, "fleet")?,
                row.try_get("open")?,
                row.try_get("reviewed")?,
                row.try_get("fleet_decided")?,
                row.try_get("attention")?,
            ),
            matching: models::MatchingCounts::new(
                groups(row, "matching")?,
                models::FindingKindCounts::new(
                    row.try_get("kind_all")?,
                    row.try_get("kind_vulnerability")?,
                    row.try_get("kind_licence")?,
                ),
                statuses(row, "matching")?,
                row.try_get("matching_decided")?,
            ),
        })
    }
}
