//! Issues (ARCH38): the read-only finding groups of the software in scope, cursor pages and fleet-wide counts.

mod api;
mod sentence;
mod store;

use armoury_httpapi::models::{self, SeverityGroup, TriageStatus};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, optional_time, time};
use crate::scan::Cvss;
use store::{After, Counts, Row};

/// The group of each rank, as `store::LISTED` numbers them.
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

    /// One page after `cursor` (on `artifact` only, when given), with the fleet-wide counts;
    /// None when the cursor is not one this list gave.
    pub async fn page(
        &self,
        cursor: Option<&str>,
        limit: u32,
        needs_attention: bool,
        artifact: Option<Uuid>,
    ) -> Result<Option<models::FindingGroupList>, Error> {
        let after = match cursor.map(decode) {
            Some(None) => return Ok(None),
            Some(after) => after,
            None => None,
        };
        let (rows, counts) = store::read(
            &self.pool,
            after.as_ref(),
            i64::from(limit),
            needs_attention,
            artifact,
        )
        .await?;
        let mut page = models::FindingGroupPage::new(counts.total, counts_of(&counts));
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| encode(&row.after()));
        }
        let items = rows.into_iter().map(item).collect::<Result<_, _>>()?;
        Ok(Some(models::FindingGroupList::new(items, page)))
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
    let in_range =
        after.places >= 0 && (0..=6).contains(&after.rank) && (0..=1).contains(&after.kev_rank);
    (in_range && !texts.iter().any(|text| text.contains('\0'))).then_some(after)
}

/// Stable while the key ID and package version stay the same; a hash, so it fits a URL.
fn id(row: &Row) -> String {
    let key = [
        &row.vulnerability_id,
        &row.package_type,
        &row.package_name,
        &row.package_version,
    ];
    let digest = Sha256::digest(serde_json::json!(key).to_string());
    hex::encode(&digest[..16])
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
    let group = usize::try_from(row.rank)
        .ok()
        .and_then(|rank| GROUPS.get(rank).copied())
        .ok_or(Error::Rank(row.rank))?;
    let triage_status = row
        .triage_status
        .parse::<TriageStatus>()
        .map_err(Error::Status)?;
    let mut issue = models::FindingGroup::new(
        id(&row),
        row.vulnerability_id.clone(),
        package,
        group,
        row.kev,
        row.places,
        place,
        triage_status,
        row.needs_attention,
        models::FindingFix::new(row.fix_state.clone(), row.fix_versions.clone()),
    );
    let text = row.description.as_deref().and_then(sentence::first);
    issue.sentence = match (text, row.retrieved_us) {
        (Some(text), Some(retrieved)) => Some(models::IssueSentence::new(
            text.to_owned(),
            "grype_db".to_owned(),
            time(retrieved)?,
        )),
        _ => None,
    };
    issue.details = Some(details(&row)?);
    Ok(issue)
}

/// The technical details, each datum with its source's retrieval time (Story 4.3).
fn details(row: &Row) -> Result<models::IssueDetails, Error> {
    let mut details = models::IssueDetails::new(row.aliases.clone());
    if let (Some(added), Some(version), Some(at)) = (
        &row.kev_added,
        &row.kev_version,
        optional_time(row.kev_retrieved_us)?,
    ) {
        details.kev = Some(models::KevDetail::new(added.clone(), version.clone(), at));
    }
    if let (Some(value), Some(id), Some(version), Some(at)) = (
        row.epss_value,
        &row.epss_id,
        &row.epss_version,
        optional_time(row.epss_retrieved_us)?,
    ) {
        details.epss = Some(models::EpssDetail::new(
            value,
            id.clone(),
            version.clone(),
            at,
        ));
    }
    // CVSS is the Grype record's, so it is as of the Grype DB that gave the record.
    if let (Some(stored), Some(retrieved)) = (&row.cvss, optional_time(row.retrieved_us)?) {
        let entries: Vec<Cvss> = serde_json::from_str(stored).map_err(Error::Cvss)?;
        let cvss = entries.into_iter().map(|entry| {
            let mut detail = models::CvssDetail::new(
                entry.record,
                entry.version,
                entry.vector,
                entry.base_score.0,
                retrieved,
            );
            detail.source = entry.source;
            detail
        });
        details.cvss = Some(cvss.collect());
    }
    Ok(details)
}

fn counts_of(counts: &Counts) -> models::FindingCounts {
    models::FindingCounts::new(
        models::SeverityGroupCounts::new(
            counts.licence,
            counts.critical,
            counts.high,
            counts.medium,
            counts.low,
            counts.negligible,
            counts.unrated,
        ),
        counts.exploited,
        models::TriageStatusCounts::new(
            counts.untriaged,
            counts.not_affected,
            counts.mitigated,
            counts.accepted,
            counts.fix_planned,
        ),
        counts.open,
        counts.reviewed,
        counts.needs_attention,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_reads_back_and_anything_else_is_refused() {
        let valid = || After {
            rank: 1,
            kev_rank: 1,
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
        let forged: [fn(&mut After); 9] = [
            |after| after.places = i64::MIN,
            |after| after.places = -1,
            |after| after.rank = -1,
            |after| after.rank = 7,
            |after| after.kev_rank = 2,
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
}
