//! The CVSS entries of a match's Grype records, as `scan.findings.cvss` stores them (Story 4.3).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// One `cvss[]` entry as Grype reports it.
#[derive(Deserialize)]
pub(super) struct Reported {
    source: Option<String>,
    #[serde(default)]
    version: String,
    #[serde(default)]
    vector: String,
    metrics: Option<Metrics>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metrics {
    base_score: Option<f64>,
}

/// One stored CVSS entry: the record that carries it, who scored it, and the score.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cvss {
    pub record: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub version: String,
    pub vector: String,
    pub base_score: Score,
}

/// A finite base score; ordered so a finding stays sortable.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Score(pub f64);

impl PartialEq for Score {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Score {}

impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Score {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The entries of each record in order (the match's own first), without exact repeats; an entry
/// without a vector or a finite score is dropped.
pub(super) fn entries<'a>(
    records: impl Iterator<Item = (&'a str, &'a [Reported])>,
    clean: fn(&str) -> String,
) -> Vec<Cvss> {
    let mut kept: Vec<Cvss> = Vec::new();
    for (record, reported) in records {
        for entry in reported {
            let score = entry
                .metrics
                .as_ref()
                .and_then(|metrics| metrics.base_score);
            let Some(score) = score.filter(|score| score.is_finite()) else {
                continue;
            };
            let cvss = Cvss {
                record: clean(record),
                source: entry
                    .source
                    .as_deref()
                    .map(clean)
                    .filter(|source| !source.is_empty()),
                version: clean(&entry.version),
                vector: clean(&entry.vector),
                base_score: Score(score),
            };
            if !cvss.vector.is_empty() && !kept.contains(&cvss) {
                kept.push(cvss);
            }
        }
    }
    kept
}
