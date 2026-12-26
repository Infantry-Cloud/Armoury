//! Issues (ARCH38): the read-only finding groups of the software in scope, cursor pages, fleet-wide counts and one issue
//! with why it has its place in the order.

mod api;
mod counts;
mod details;
mod explained;
mod row;
mod sentence;
mod store;

use armoury_httpapi::models::{self, SeverityGroup, TriageStatus};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sqlx::PgPool;

use super::{Error, time};
use crate::triage;
use row::Row;
pub(crate) use row::id as issue_id;
use store::{After, Filters};

/// The group of each rank, as `ranking::order` numbers them.
const GROUPS: [SeverityGroup; 7] = [
    SeverityGroup::Licence,
    SeverityGroup::Critical,
    SeverityGroup::High,
    SeverityGroup::Medium,
    SeverityGroup::Low,
    SeverityGroup::Negligible,
    SeverityGroup::Unrated,
];

#[derive(Clone, Debug)]
pub struct Issues {
    pool: PgPool,
}

impl Issues {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// One page of the filtered list after `cursor`, with its counts; None when the cursor is not one
    /// this list gave or the search has a NUL, which Postgres text refuses. A blank search is none.
    pub async fn page(
        &self,
        cursor: Option<&str>,
        limit: u32,
        mut filters: Filters,
    ) -> Result<Option<models::FindingGroupList>, Error> {
        let after = match cursor.map(decode) {
            Some(None) => return Ok(None),
            Some(after) => after,
            None => None,
        };
        filters.search = filters.search.filter(|text| !text.trim().is_empty());
        if filters
            .search
            .as_ref()
            .is_some_and(|text| text.contains('\0'))
        {
            return Ok(None);
        }
        let (rows, counts) =
            store::read(&self.pool, after.as_ref(), i64::from(limit), &filters).await?;
        let mut page = models::FindingGroupPage::new(counts.total, counts.fleet, counts.matching);
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| encode(&row.after()));
        }
        let items = rows.into_iter().map(item).collect::<Result<_, _>>()?;
        Ok(Some(models::FindingGroupList::new(items, page)))
    }

    /// The issue with this ID and why it has its place in the order; None when no issue has it.
    pub async fn detail(&self, id: &str) -> Result<Option<models::FindingDetail>, Error> {
        if !is_issue_id(id) {
            return Ok(None);
        }
        let Some(one) = store::read_one(&self.pool, id).await? else {
            return Ok(None);
        };
        let order = explained::order(&one)?;
        let checked_at = time(one.checked_us)?;
        let decisions = one
            .decisions
            .into_iter()
            .map(triage::Decision::model)
            .collect::<Result<_, _>>()?;
        Ok(Some(models::FindingDetail::new(
            item(one.row)?,
            order,
            decisions,
            checked_at,
            one.vendor_claims,
        )))
    }
}

/// The cursor is the sort key as base64url JSON: opaque to clients, checked when read back.
fn encode(after: &After) -> Option<String> {
    serde_json::to_vec(after)
        .ok()
        .map(|json| URL_SAFE_NO_PAD.encode(json))
}

/// Only a key this list could give: `-places` must not overflow, and Postgres text refuses NUL.
fn decode(cursor: &str) -> Option<After> {
    let json = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    let after: After = serde_json::from_slice(&json).ok()?;
    let texts = [
        &after.vulnerability_id,
        &after.name,
        &after.version,
        &after.package_type,
    ];
    let in_range = after.places >= 0
        && (0..=6).contains(&after.rank)
        && (0..=1).contains(&after.lead_rank)
        && is_epss_rank(&after.epss_rank);
    (in_range && !texts.iter().any(|text| text.contains('\0'))).then_some(after)
}

/// A decimal from -1 to 1 in plain notation, as Postgres writes a `numeric`.
fn is_epss_rank(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match digits.split_once('.') {
        Some((_, "")) => return false,
        Some((whole, fraction)) => (whole, fraction),
        None => (digits, ""),
    };
    match whole {
        "0" => fraction.bytes().all(|byte| byte.is_ascii_digit()),
        "1" => fraction.bytes().all(|byte| byte == b'0'),
        _ => false,
    }
}

/// The form of every issue ID; anything else names no issue.
pub(crate) fn is_issue_id(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn group(rank: i32) -> Result<SeverityGroup, Error> {
    usize::try_from(rank)
        .ok()
        .and_then(|rank| GROUPS.get(rank).copied())
        .ok_or(Error::Rank(rank))
}

/// The rank of a group, as `GROUPS` lists them.
fn rank_of(group: SeverityGroup) -> i32 {
    match group {
        SeverityGroup::Licence => 0,
        SeverityGroup::Critical => 1,
        SeverityGroup::High => 2,
        SeverityGroup::Medium => 3,
        SeverityGroup::Low => 4,
        SeverityGroup::Negligible => 5,
        SeverityGroup::Unrated => 6,
    }
}

fn item(row: Row) -> Result<models::FindingGroup, Error> {
    let mut package = models::FindingPackage::new(
        row.package_name.clone(),
        row.package_version.clone(),
        row.package_type.clone(),
    );
    package.purl = row.purl.clone().filter(|purl| !purl.is_empty());
    let mut place = models::FindingPlace::new(row.place_name.clone());
    place.version = row.place_version.clone();
    let status = |stored: &str| stored.parse::<TriageStatus>().map_err(Error::Status);
    let sources = row
        .sources
        .iter()
        .map(|source| source.parse::<models::FindingSource>())
        .collect::<Result<_, _>>()
        .map_err(Error::Source)?;
    let mut issue = models::FindingGroup::new(
        row.id.clone(),
        row.vulnerability_id.clone(),
        package,
        group(row.rank)?,
        row.kev,
        row.places,
        place,
        status(&row.triage_status)?,
        row.mixed,
        row.own_decisions,
        row.needs_attention,
        models::FindingFix::new(row.fix_state.clone(), row.fix_versions.clone()),
        sources,
    );
    issue.artifact_status = row.artifact_status.as_deref().map(status).transpose()?;
    issue.sentence = details::sentence(&row)?;
    issue.details = Some(details::details(&row)?);
    issue.decision = row.decision.0.map(triage::Decision::model).transpose()?;
    Ok(issue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_reads_back_and_anything_else_is_refused() {
        let valid = || After {
            rank: 1,
            lead_rank: 1,
            epss_rank: "-0.94358".to_owned(),
            places: 3,
            vulnerability_id: "CVE-2021-44228".to_owned(),
            name: "log4j-core".to_owned(),
            version: "2.14.1".to_owned(),
            package_type: "java-archive".to_owned(),
        };
        let after = valid();
        let cursor = encode(&after).unwrap();
        assert_eq!(decode(&cursor), Some(after));
        for bad in ["", "not a cursor", "W10", "eyJyYW5rIjoxfQ"] {
            assert_eq!(decode(bad), None, "{bad}");
        }
        // A cursor from before Story 5.1, with the KEV rank and no EPSS rank.
        let old = serde_json::json!({ "rank": 1, "kev_rank": 1, "places": 3,
            "vulnerability_id": "CVE-2021-44228", "name": "log4j-core", "version": "2.14.1",
            "package_type": "java-archive" });
        assert_eq!(decode(&URL_SAFE_NO_PAD.encode(old.to_string())), None);
        let forged: [fn(&mut After); 10] = [
            |after| after.places = i64::MIN,
            |after| after.places = -1,
            |after| after.rank = -1,
            |after| after.rank = 7,
            |after| after.lead_rank = 2,
            |after| after.epss_rank = "NaN".to_owned(),
            |after| after.vulnerability_id = "CVE\0".to_owned(),
            |after| after.name = "\0".to_owned(),
            |after| after.version = "1\0".to_owned(),
            |after| after.package_type = "\0npm".to_owned(),
        ];
        for forge in forged {
            let mut after = valid();
            forge(&mut after);
            assert_eq!(decode(&encode(&after).unwrap()), None, "{after:?}");
        }
    }

    #[test]
    fn a_cursor_holds_only_an_epss_rank_the_order_can_give() {
        for good in ["0", "1", "-1", "-0.94358", "-0.10", "0.00000", "-1.000"] {
            assert!(is_epss_rank(good), "{good}");
        }
        for bad in [
            "", "-", "--0", "+0", ".5", "0.", "-1.01", "2", "00", "NaN", "Infinity", "-1e-3",
            "0.1 ", "0,1", "0.5.1", "٠",
        ] {
            assert!(!is_epss_rank(bad), "{bad}");
        }
    }

    #[test]
    fn each_group_filters_by_the_rank_it_is_listed_under() {
        for (rank, listed) in (0..).zip(GROUPS) {
            assert_eq!(rank_of(listed), rank);
        }
    }

    #[test]
    fn only_the_form_of_an_issue_id_reaches_the_database() {
        assert!(is_issue_id("0123456789abcdef0123456789abcdef"));
        for bad in ["", "unknown", "0123456789ABCDEF0123456789ABCDEF", "\0"] {
            assert!(!is_issue_id(bad), "{bad}");
        }
    }
}
