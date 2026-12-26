//! The audit trail (Story 5.5): the one read of the ledger, for the fleet, for one subject and for
//! one entry, in keyset pages with the newest entry first.

mod names;
mod store;

use std::collections::HashMap;

use armoury_httpapi::models::{self, AuditSubjectKind};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{Error, Ledger};
use crate::{
    httpapi::cursor::{decode, encode},
    posture::is_issue_id,
    triage,
};
use store::Row;

/// What a page shows; every filter that is set applies.
#[derive(Debug, Default)]
pub struct Filters {
    pub entry_type: Option<String>,
    pub kind: Option<AuditSubjectKind>,
    /// The entries about any of these exact subjects.
    pub subjects: Option<Vec<String>>,
    /// The first time that is in, in Unix microseconds.
    pub from_us: Option<i64>,
    /// The first time that is not in.
    pub to_us: Option<i64>,
}

/// Where a page starts: the last entry of the previous page.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct After {
    seq: i64,
    recorded_us: i64,
}

impl After {
    /// A forged time outside what a ledger entry can hold would make Postgres fail the read.
    fn in_range(&self) -> bool {
        jiff::Timestamp::from_microsecond(self.recorded_us)
            .is_ok_and(|recorded| recorded >= jiff::Timestamp::UNIX_EPOCH)
    }
}

/// What a list request asks for, or why it is refused.
struct Asked {
    filters: Filters,
    subject: Option<String>,
}

const NOT_TEXT: &str = "a filter has a character it cannot read";
pub const BAD_CURSOR: &str = "the cursor is not one this list gave";

impl Asked {
    fn checked(query: &models::ListAuditEntriesQueryParams) -> Result<Self, &'static str> {
        // Postgres text refuses NUL.
        let texts = [&query.entry_type, &query.subject];
        if texts.into_iter().flatten().any(|text| text.contains('\0')) {
            return Err(NOT_TEXT);
        }
        if let (Some(from), Some(to)) = (query.from, query.to)
            && from > to
        {
            return Err("its start is after its end");
        }
        // No entry is older than the epoch, and Postgres cannot hold every earlier time.
        let since_epoch =
            |time: jiff::Timestamp| time.max(jiff::Timestamp::UNIX_EPOCH).as_microsecond();
        Ok(Self {
            filters: Filters {
                entry_type: query.entry_type.clone(),
                kind: query.subject_kind,
                subjects: None,
                from_us: query.from.map(since_epoch),
                to_us: query.to.map(since_epoch),
            },
            subject: query.subject.clone(),
        })
    }
}

impl Ledger {
    /// One transaction for the parts of an answer, so its total and its rows agree.
    async fn snapshot(&self) -> sqlx::Result<sqlx::Transaction<'static, sqlx::Postgres>> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await?;
        Ok(transaction)
    }

    /// One page of the ledger; the inner `Err` says why the request is not valid.
    pub(super) async fn entries(
        &self,
        query: &models::ListAuditEntriesQueryParams,
        limit: u32,
    ) -> Result<Result<models::AuditEntryList, &'static str>, Error> {
        let Asked {
            mut filters,
            subject,
        } = match Asked::checked(query) {
            Ok(asked) => asked,
            Err(reason) => return Ok(Err(reason)),
        };
        let mut transaction = self.snapshot().await?;
        if let Some(subject) = subject {
            filters.subjects = Some(related(&mut transaction, subject).await?);
        }
        let list = page(&mut transaction, &filters, query.cursor.as_deref(), limit).await?;
        transaction.commit().await?;
        Ok(list.ok_or(BAD_CURSOR))
    }

    /// One entry with its content; None when the ledger has no such entry.
    pub(super) async fn entry(&self, id: Uuid) -> Result<Option<models::AuditEntryDetail>, Error> {
        let mut transaction = self.snapshot().await?;
        let Some(whole) = store::entry(&mut transaction, id).await? else {
            return Ok(None);
        };
        let known = names::known(&mut transaction, &[&whole.row]).await?;
        transaction.commit().await?;
        let mut detail = models::AuditEntryDetail::new(model(whole.row, &known)?);
        detail.content = whole.content;
        detail.content_digest = whole.payload_digest;
        Ok(Some(detail))
    }
}

/// `subject`, and for a finding in scope the subjects of the decisions that apply to it now: a
/// decision keeps the ID of the vulnerability ID that it was made under.
async fn related(connection: &mut PgConnection, subject: String) -> Result<Vec<String>, Error> {
    let mut subjects = match subject.strip_prefix("finding:") {
        Some(id) if is_issue_id(id) => triage::subjects(connection, id).await?,
        _ => Vec::new(),
    };
    subjects.push(subject);
    Ok(subjects)
}

/// One page of the entries that match, newest first; None for a cursor that this list did not give.
pub async fn page(
    connection: &mut PgConnection,
    filters: &Filters,
    cursor: Option<&str>,
    limit: u32,
) -> Result<Option<models::AuditEntryList>, Error> {
    let after = match cursor.map(decode::<After>) {
        None => None,
        Some(Some(after)) if after.in_range() => Some(after),
        Some(_) => return Ok(None),
    };
    let (rows, total) = store::page(connection, filters, after.as_ref(), i64::from(limit)).await?;
    let known = names::known(connection, &rows.iter().collect::<Vec<_>>()).await?;
    let mut page = models::Page::new(total);
    if rows.len() == limit as usize {
        page.next_cursor = rows.last().and_then(|row| {
            encode(&After {
                seq: row.seq,
                recorded_us: row.recorded_us,
            })
        });
    }
    let items = rows
        .into_iter()
        .map(|row| model(row, &known))
        .collect::<Result<_, _>>()?;
    Ok(Some(models::AuditEntryList::new(items, page)))
}

/// The entry in contract words. An odd value in its content is left out: every entry stays readable.
fn model(row: Row, known: &names::Known) -> Result<models::AuditEntry, Error> {
    let recorded_at = jiff::Timestamp::from_microsecond(row.recorded_us)
        .map_err(|_| Error::Time(row.recorded_us))?;
    let name = names::name(&row, known);
    let mut entry = models::AuditEntry::new(
        row.id,
        row.seq,
        recorded_at,
        row.entry_type,
        row.subject.clone(),
        names::kind(&row.subject),
        row.actor,
        versions(&row.tool_versions),
        row.superseded_by,
    );
    entry.subject_name = name;
    entry.supersedes = row.supersedes;
    match entry.entry_type.as_str() {
        "scan.completed" => {
            entry.finding_count = row.finding_count.and_then(|count| count.parse().ok());
        }
        "triage.decision_recorded" => {
            entry.decision = row.status.and_then(|status| {
                let mut decision = models::AuditDecision::new(status.parse().ok()?);
                decision.reason = row.justification;
                decision.software = row.software_name.map(|name| {
                    let mut software = models::FindingPlace::new(name);
                    software.version = row.software_version;
                    software
                });
                Some(decision)
            });
        }
        kind if kind.starts_with("enrichment.") => entry.feed_version = row.version,
        _ => {}
    }
    Ok(entry)
}

/// The tool versions as text; a non-text value keeps its JSON form, and null is no version.
fn versions(json: &str) -> HashMap<String, String> {
    let values: HashMap<String, serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    values
        .into_iter()
        .filter_map(|(name, value)| match value {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) => Some((name, text)),
            other => Some((name, other.to_string())),
        })
        .collect()
}

#[cfg(test)]
mod tests;
