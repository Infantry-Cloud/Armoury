//! The posture's caveats: a plain technical sentence for each part the answer does not cover.

use armoury_httpapi::models::{self, GapKind};

use super::{freshness, runtime};
use crate::feeds::UpdateFailure;

/// What the caveats need to know of the vulnerability database besides its freshness.
pub struct Database<'a> {
    pub current: Option<&'a str>,
    pub missing: &'a str,
    pub failure: Option<&'a UpdateFailure>,
}

/// What the caveats need to know of an enrichment source (Stories 4.3, 4.4) besides its freshness.
pub struct Enriched<'a> {
    /// `kev`, `epss`, `cve_list` or `osv`, as its freshness entry names it.
    pub feed: &'a str,
    /// The current snapshot's version; None without one.
    pub version: Option<&'a str>,
    pub failure: Option<&'a UpdateFailure>,
}

/// Plain technical sentences for every part the answer does not cover; none when it is complete.
pub fn caveats(
    coverage: &models::Coverage,
    gaps: &[models::PostureGap],
    freshness: &[models::FreshnessFeed],
    sources: &[models::ProvenanceSource],
    database: &Database<'_>,
    enriched: &[Enriched<'_>],
) -> Vec<String> {
    let missing_db = database.missing;
    let mut caveats = Vec::new();
    for gap in gaps {
        let count = gap.count;
        let url = gap.source.as_ref().map_or("", |source| source.url.as_str());
        caveats.push(match gap.kind {
            GapKind::Waiting => format!(
                "{count} of {} artifacts in scope are not scanned yet.",
                coverage.in_scope
            ),
            GapKind::Failed => format!("{count} artifacts have a failed SBOM or scan."),
            GapKind::Unsupported => {
                format!("{count} artifacts are of a type that Syft cannot catalogue.")
            }
            GapKind::NoDatabase => {
                format!("{count} artifacts are not scanned: {missing_db}.")
            }
            GapKind::Unreachable => format!(
                "The connection {url} is failing; its {count} artifacts are as of its last enumeration."
            ),
            GapKind::NotReporting | GapKind::Unmatched => runtime::caveat(gap),
        });
    }
    caveats.extend(runtime::unresolved(coverage));
    for feed in freshness.iter().filter(|feed| feed.stale) {
        caveats.push(match (feed.feed.as_str(), feed.as_of) {
            ("vulnerability_db", _) if database.failure.is_some() => failed_update(database),
            ("vulnerability_db", None) => {
                format!("No vulnerability database is present: {missing_db}.")
            }
            ("vulnerability_db", Some(built)) => {
                format!(
                    "The vulnerability database was built at {built}, past its freshness threshold."
                )
            }
            // NOTE: an old or failed bundle leaves its feeds stale, and their entries carry the caveat.
            ("bundle", _) => continue,
            (name @ ("kev" | "epss" | "cve_list" | "osv"), as_of) => {
                let source = enriched.iter().find(|source| source.feed == name);
                stale_enrichment(name, as_of, source)
            }
            (_, as_of) => format!(
                "The oldest enumeration finished at {}, more than {} re-enumeration intervals ago.",
                as_of.map_or_else(String::new, |at| at.to_string()),
                freshness::SBOM_INDEX_INTERVALS
            ),
        });
    }
    let older: i64 = sources
        .iter()
        .filter(|source| source.name == "grype_db" && source.current == Some(false))
        .map(|source| source.count)
        .sum();
    let current_present = sources.iter().any(|source| source.current == Some(true));
    if current_present && older > 0 {
        caveats.push(format!(
            "{older} artifacts were scanned with an older vulnerability database than the current one."
        ));
    }
    caveats
}

/// A stale enrichment source: its failed check, its missing snapshot or its age.
fn stale_enrichment(
    feed: &str,
    as_of: Option<jiff::Timestamp>,
    source: Option<&Enriched<'_>>,
) -> String {
    let (what, was, missing) = match feed {
        "kev" => (
            "KEV catalogue",
            "was",
            "No KEV catalogue is present, so no issue is marked actively exploited.",
        ),
        "epss" => (
            "EPSS scores",
            "were",
            "No EPSS scores are present, so no issue shows an EPSS value.",
        ),
        "cve_list" => (
            "CVE List records",
            "were",
            "No CVE List records are present, so no issue shows its CNA description or CVSS.",
        ),
        _ => (
            "OSV records",
            "were",
            "No OSV records are present, so no issue shows its OSV advisory.",
        ),
    };
    let version = source.and_then(|source| source.version);
    match (source.and_then(|source| source.failure), version, as_of) {
        (Some(failure), Some(version), _) => format!(
            "The {what} update failed at {}: {}; {version} stays active.",
            failure.at, failure.reason
        ),
        (Some(failure), None, _) => format!(
            "The {what} update failed at {}: {}; none is active yet.",
            failure.at, failure.reason
        ),
        (None, _, None) => missing.to_owned(),
        (None, _, Some(at)) => {
            format!("The {what} {was} last checked at {at}, past its freshness threshold.")
        }
    }
}

/// The failed update, and the version that stays active.
fn failed_update(database: &Database<'_>) -> String {
    let (at, reason) = database.failure.map_or((String::new(), ""), |failure| {
        (failure.at.to_string(), failure.reason.as_str())
    });
    match database.current {
        Some(version) => format!(
            "The vulnerability database update failed at {at}: {reason}; {version} stays active."
        ),
        None => format!(
            "The vulnerability database update failed at {at}: {reason}; no vulnerability database is active yet."
        ),
    }
}
