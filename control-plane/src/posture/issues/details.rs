//! An issue's sentence by the Q2 precedence and its technical details: each source's values with
//! that source's retrieval time, none replacing another (Stories 4.3, 4.4).

use armoury_httpapi::models;
use serde::Deserialize;

use super::{sentence, store::Row};
use crate::{
    posture::{Error, optional_time},
    scan::Cvss,
};

/// One CNA metric as `enrichment.cve_records.cvss` stores it.
#[derive(Deserialize)]
struct CnaCvss {
    version: String,
    vector: String,
    base_score: f64,
}

/// One OSV `severity[]` entry as `enrichment.osv_records.severity` stores it.
#[derive(Deserialize)]
struct OsvSeverity {
    #[serde(rename = "type")]
    kind: String,
    score: String,
}

/// The first sentence of the first source with a description (Q2 precedence): the CNA's, the Grype
/// DB record's, then the OSV `summary`, else its `details`; labelled with that source.
pub fn sentence(row: &Row) -> Result<Option<models::IssueSentence>, Error> {
    let osv = row
        .osv_summary
        .as_deref()
        .and_then(sentence::first)
        .or_else(|| row.osv_details.as_deref().and_then(sentence::first));
    let candidates = [
        (
            row.cna_description.as_deref().and_then(sentence::first),
            "cve_list",
            row.cna_retrieved_us,
        ),
        (
            row.description.as_deref().and_then(sentence::first),
            "grype_db",
            row.retrieved_us,
        ),
        (osv, "osv", row.osv_retrieved_us),
    ];
    for (text, source, retrieved) in candidates {
        if let (Some(text), Some(retrieved)) = (text, optional_time(retrieved)?) {
            return Ok(Some(models::IssueSentence::new(
                text.to_owned(),
                source.to_owned(),
                retrieved,
            )));
        }
    }
    Ok(None)
}

/// The technical details, each datum with its source's retrieval time.
pub fn details(row: &Row) -> Result<models::IssueDetails, Error> {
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
    // CVSS is the Grype record's, as of the Grype DB that gave it; an OSV finding's (source `osv`,
    // Story 4.13) is as of the OSV snapshot, and without a joined OSV record it is left out, never
    // dated by the Grype DB.
    if let (Some(stored), Some(retrieved)) = (&row.cvss, optional_time(row.retrieved_us)?) {
        let entries: Vec<Cvss> = serde_json::from_str(stored).map_err(Error::Cvss)?;
        let osv_retrieved = optional_time(row.osv_retrieved_us)?;
        let cvss = entries.into_iter().filter_map(|entry| {
            let at = if entry.source.as_deref() == Some("osv") {
                osv_retrieved?
            } else {
                retrieved
            };
            let mut detail = models::CvssDetail::new(
                entry.record,
                entry.version,
                entry.vector,
                entry.base_score.0,
                at,
            );
            detail.source = entry.source;
            Some(detail)
        });
        details.cvss = Some(cvss.collect());
    }
    if let (Some(id), Some(stored), Some(version), Some(at)) = (
        &row.cna_id,
        &row.cna_cvss,
        &row.cna_version,
        optional_time(row.cna_retrieved_us)?,
    ) {
        let entries: Vec<CnaCvss> = serde_json::from_str(stored).map_err(Error::Cvss)?;
        let cvss = entries
            .into_iter()
            .map(|entry| models::CnaCvss::new(entry.version, entry.vector, entry.base_score))
            .collect();
        let assigner = row.cna_assigner.clone().unwrap_or_default();
        details.cna = Some(models::CnaDetail::new(
            id.clone(),
            assigner,
            cvss,
            version.clone(),
            at,
        ));
    }
    if let (Some(id), Some(stored), Some(version), Some(at)) = (
        &row.osv_id,
        &row.osv_severity,
        &row.osv_version,
        optional_time(row.osv_retrieved_us)?,
    ) {
        let entries: Vec<OsvSeverity> = serde_json::from_str(stored).map_err(Error::Cvss)?;
        let severity = entries
            .into_iter()
            .map(|entry| models::OsvSeverity::new(entry.kind, entry.score))
            .collect();
        details.osv = Some(models::OsvDetail::new(
            id.clone(),
            severity,
            version.clone(),
            at,
        ));
    }
    Ok(details)
}
