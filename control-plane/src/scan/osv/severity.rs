//! An OSV record's severity: the base score of its CVSS v4, else v3.x, else v2 vector, else an `Ubuntu`
//! word, else its `database_specific` word, else critical for a malicious package, else unrated; each
//! vector that parses kept with the source `osv`.
//! NOTE: a change of these rules needs a new `RULES` in `scan/osv/follow.rs`.

use super::merge::Candidate;
use crate::{
    enrichment::osv::DATABASE_SPECIFIC,
    scan::grype::{Cvss, Score, Severity},
};

/// The ID prefix of a malicious-package record: the installed package itself is the attack.
const MALICIOUS: &str = "MAL-";

/// A base score's group: critical from 9.0, high from 7.0, medium from 4.0, low from 0.1.
fn group(score: f64) -> Severity {
    match score {
        score if score >= 9.0 => Severity::Critical,
        score if score >= 7.0 => Severity::High,
        score if score >= 4.0 => Severity::Medium,
        score if score >= 0.1 => Severity::Low,
        _ => Severity::Negligible,
    }
}

/// The record's severity and each CVSS vector that parses.
pub fn severity(record: &Candidate) -> (Severity, Vec<Cvss>) {
    let mut scored: Vec<(u8, Cvss)> = Vec::new();
    for entry in &record.severity {
        let Ok(parsed) = entry.score.parse::<cvss::Cvss>() else {
            continue;
        };
        let (rank, version) = match parsed {
            cvss::Cvss::CvssV40(_) => (0, "4.0"),
            cvss::Cvss::CvssV31(_) => (1, "3.1"),
            cvss::Cvss::CvssV30(_) => (1, "3.0"),
            cvss::Cvss::CvssV20(_) => (2, "2.0"),
            _ => continue,
        };
        let cvss = Cvss {
            record: record.id.clone(),
            source: Some("osv".to_owned()),
            version: version.to_owned(),
            vector: entry.score.clone(),
            base_score: Score(parsed.score()),
        };
        scored.push((rank, cvss));
    }
    let best = scored.iter().min_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then(right.1.base_score.cmp(&left.1.base_score))
    });
    let worded = |kind: &str| {
        record
            .severity
            .iter()
            .filter(|entry| entry.kind == kind)
            .filter_map(|entry| word(&entry.score))
            .min()
    };
    let severity = best
        .map(|(_, cvss)| group(cvss.base_score.0))
        .or_else(|| worded("Ubuntu"))
        .or_else(|| worded(DATABASE_SPECIFIC))
        .or_else(|| {
            record
                .id
                .starts_with(MALICIOUS)
                .then_some(Severity::Critical)
        })
        .unwrap_or(Severity::Unrated);
    (severity, scored.into_iter().map(|(_, cvss)| cvss).collect())
}

fn word(text: &str) -> Option<Severity> {
    match text.trim().to_ascii_lowercase().as_str() {
        "critical" => Some(Severity::Critical),
        "high" => Some(Severity::High),
        "medium" | "moderate" => Some(Severity::Medium),
        "low" => Some(Severity::Low),
        "negligible" => Some(Severity::Negligible),
        _ => None,
    }
}
