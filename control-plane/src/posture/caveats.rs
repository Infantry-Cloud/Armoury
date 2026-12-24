//! The posture's caveats: a plain sentence for each part the answer does not cover; one plain-words
//! caveat per stale feed, written once into its freshness entry and the caveat list (Story 4.7).

use armoury_httpapi::models::{self, FeedName, GapKind};
use jiff::Timestamp;

use super::{freshness, runtime};

/// The feeds that a freshness entry can name with a caveat or a `feed_missing` gap.
const FEEDS: [(&str, FeedName); 7] = [
    ("vulnerability_db", FeedName::VulnerabilityDb),
    ("kev", FeedName::Kev),
    ("epss", FeedName::Epss),
    ("cve_list", FeedName::CveList),
    ("osv", FeedName::Osv),
    ("end_of_life", FeedName::EndOfLife),
    ("bundle", FeedName::Bundle),
];

/// A feed in plain words: what it is (technical term in brackets) and what its age puts at risk.
struct Words {
    subject: &'static str,
    plural: bool,
    consequence: &'static str,
}

fn words(feed: FeedName) -> Words {
    let (subject, plural, consequence) = match feed {
        FeedName::VulnerabilityDb => (
            "vulnerability data (Grype DB)",
            false,
            "new findings may be missing",
        ),
        FeedName::Kev => (
            "exploited list (KEV)",
            false,
            "Actively exploited may be out of date",
        ),
        FeedName::Epss => (
            "exploit prediction (EPSS)",
            false,
            "EPSS scores may be out of date",
        ),
        FeedName::CveList => (
            "CVE records (CVE List)",
            true,
            "descriptions and CVSS scores may be out of date",
        ),
        FeedName::Osv => (
            "open source advisories (OSV)",
            true,
            "OSV advisories may be out of date",
        ),
        FeedName::EndOfLife => (
            "end-of-life data (endoflife.date)",
            false,
            "end-of-life dates may be out of date",
        ),
        FeedName::Bundle => (
            "offline update (feed bundle)",
            false,
            "findings and their details may be out of date",
        ),
    };
    Words {
        subject,
        plural,
        consequence,
    }
}

/// The feed a freshness entry names; None for `sbom_index`.
pub fn feed_name(feed: &str) -> Option<FeedName> {
    FEEDS
        .iter()
        .find(|(name, _)| *name == feed)
        .map(|(_, named)| *named)
}

/// An age in words, as the web's `shortDuration`: under 1 h "N min", under 48 h "N h", else "N days".
pub fn age_words(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < 3_600 {
        format!("{} min", (seconds / 60).max(1))
    } else if seconds < 48 * 3_600 {
        format!("{} h", seconds / 3_600)
    } else {
        format!("{} days", seconds / 86_400)
    }
}

/// The one caveat of a stale feed: its failed update, else its age; None before it was ever loaded.
pub fn stale_caveat(
    feed: FeedName,
    as_of: Option<Timestamp>,
    failed: bool,
    now: Timestamp,
) -> Option<String> {
    let Words {
        subject,
        plural,
        consequence,
    } = words(feed);
    if failed {
        let update = if feed == FeedName::Bundle {
            "import"
        } else {
            "update"
        };
        return Some(format!(
            "The last {update} of the {subject} failed, so {consequence}."
        ));
    }
    let age = age_words(now.duration_since(as_of?).as_secs());
    let verb = if plural { "are" } else { "is" };
    Some(format!("The {subject} {verb} {age} old, so {consequence}."))
}

/// Writes each stale feed's caveat into its entry; returns the never-loaded feeds, in strip order.
/// Air-gapped, a stale bundle's caveat speaks for its feeds, which add none.
pub fn mark_stale(
    freshness: &mut [models::FreshnessFeed],
    now: Timestamp,
    air_gapped: bool,
) -> Vec<FeedName> {
    let bundle_stale = freshness
        .iter()
        .any(|entry| entry.feed == "bundle" && entry.stale);
    let mut missing = Vec::new();
    for entry in freshness.iter_mut().filter(|entry| entry.stale) {
        let Some(feed) = feed_name(&entry.feed) else {
            continue;
        };
        if entry.as_of.is_none() {
            missing.push(feed);
            continue;
        }
        if air_gapped && bundle_stale && feed != FeedName::Bundle {
            continue;
        }
        entry.caveat = stale_caveat(feed, entry.as_of, entry.reason.is_some(), now);
    }
    missing
}

/// The `feed_missing` gaps: air-gapped before the first import only the bundle's; never the DB's
/// while a `no_database` gap already says it is missing.
pub fn missing_gaps(missing: &[FeedName], gaps: &[models::PostureGap]) -> Vec<models::PostureGap> {
    let no_database = gaps.iter().any(|gap| gap.kind == GapKind::NoDatabase);
    let shown: Vec<FeedName> = if missing.contains(&FeedName::Bundle) {
        vec![FeedName::Bundle]
    } else {
        missing
            .iter()
            .copied()
            .filter(|feed| !(no_database && *feed == FeedName::VulnerabilityDb))
            .collect()
    };
    shown
        .into_iter()
        .map(|feed| {
            let mut gap = models::PostureGap::new(GapKind::FeedMissing, 0);
            gap.feed = Some(feed);
            gap
        })
        .collect()
}

/// The caveat of a never-loaded feed's gap, with its failed last update when its entry has a reason.
fn missing_caveat(
    feed: Option<FeedName>,
    missing_db: &str,
    freshness: &[models::FreshnessFeed],
) -> String {
    let caveat = missing_sentence(feed, missing_db);
    let failed = freshness
        .iter()
        .any(|entry| entry.reason.is_some() && feed.is_some() && feed_name(&entry.feed) == feed);
    match (failed, feed) {
        (false, _) => caveat,
        (true, Some(FeedName::Bundle)) => format!("{caveat} Its last import failed."),
        (true, _) => format!("{caveat} Its last update failed."),
    }
}

fn missing_sentence(feed: Option<FeedName>, missing_db: &str) -> String {
    match feed {
        Some(FeedName::Bundle) => "No feed bundle has been imported: import a feed bundle to load the vulnerability data and its enrichment.".to_owned(),
        Some(FeedName::Kev) => "No KEV catalogue is present, so no finding is marked actively exploited.".to_owned(),
        Some(FeedName::Epss) => "No EPSS scores are present, so no finding shows an EPSS value.".to_owned(),
        Some(FeedName::CveList) => "No CVE List records are present, so no finding shows its CNA description or CVSS.".to_owned(),
        Some(FeedName::Osv) => "No OSV records are present, so no finding shows its OSV advisory.".to_owned(),
        Some(FeedName::EndOfLife) => "No end-of-life data is present, so no package shows its end of life.".to_owned(),
        Some(FeedName::VulnerabilityDb) | None => format!("No vulnerability database is present: {missing_db}."),
    }
}

/// Plain sentences for every part the answer does not cover; none when it is complete. `missing_db`
/// says why no vulnerability database is present.
pub fn caveats(
    coverage: &models::Coverage,
    gaps: &[models::PostureGap],
    freshness: &[models::FreshnessFeed],
    sources: &[models::ProvenanceSource],
    missing_db: &str,
) -> Vec<String> {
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
            GapKind::FeedMissing => missing_caveat(gap.feed, missing_db, freshness),
            GapKind::Unreachable => format!(
                "The connection {url} is failing; its {count} artifacts are as of its last enumeration."
            ),
            GapKind::NotReporting | GapKind::Unmatched => runtime::caveat(gap),
        });
    }
    caveats.extend(runtime::unresolved(coverage));
    for feed in freshness.iter().filter(|feed| feed.stale) {
        if let Some(caveat) = &feed.caveat {
            caveats.push(caveat.clone());
        } else if feed.feed == "sbom_index" {
            caveats.push(format!(
                "The oldest enumeration finished at {}, more than {} re-enumeration intervals ago.",
                feed.as_of.map_or_else(String::new, |at| at.to_string()),
                freshness::SBOM_INDEX_INTERVALS
            ));
        }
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

#[cfg(test)]
mod tests;
