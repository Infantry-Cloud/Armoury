//! The merge of the candidate records that hold a package into one finding per key ID and package
//! that no Grype finding covers: the key ID, the aliases, the best severity and the fix.

use std::collections::{BTreeMap, BTreeSet};

use super::severity::severity;
use crate::{
    enrichment::osv::{
        Affected, Severity as Rated,
        ecosystem::package,
        ranges::{Verdict, holds},
    },
    scan::grype::{Cvss, Finding, Severity, indexable},
};

/// An SBOM package of the artifact, as `inventory.sbom_packages` keeps it.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Installed {
    pub purl: String,
    pub name: String,
    pub version: String,
    pub package_type: String,
}

/// A `grype_db` finding's package and aliases, which a record's keys must not meet.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Matched {
    pub purl: Option<String>,
    pub package_name: String,
    pub package_version: String,
    pub package_type: String,
    pub aliases: Vec<String>,
}

/// A stored OSV record that is not withdrawn.
#[derive(Debug)]
pub struct Candidate {
    pub id: String,
    /// Sorted, as stored.
    pub keys: Vec<String>,
    pub severity: Vec<Rated>,
    pub affected: Vec<Affected>,
}

/// The first CVE ID among the sorted keys, else the first key.
pub fn key_id(keys: &[String]) -> Option<&str> {
    keys.iter()
        .find(|key| key.starts_with("CVE-"))
        .or_else(|| keys.first())
        .map(String::as_str)
}

/// True when the Grype finding is on the same package: the same purl, else name, version and type.
fn same_package(matched: &Matched, installed: &Installed) -> bool {
    match &matched.purl {
        Some(purl) => *purl == installed.purl,
        None => {
            (
                &matched.package_name,
                &matched.package_version,
                &matched.package_type,
            ) == (&installed.name, &installed.version, &installed.package_type)
        }
    }
}

/// The OSV findings of one artifact, sorted, and the (package, record) pairs not evaluated.
pub fn findings(
    installed: &[Installed],
    records: &[Candidate],
    grype: &[Matched],
) -> (Vec<Finding>, usize) {
    let mut by_purl: BTreeMap<&str, &Installed> = BTreeMap::new();
    // As Grype's findings: the purl is the package ID, which one btree entry must hold.
    for row in installed.iter().filter(|row| indexable(&row.purl)) {
        by_purl.entry(row.purl.as_str()).or_insert(row);
    }
    let (mut found, mut not_evaluated) = (Vec::new(), 0);
    for (purl, row) in by_purl {
        let Some(package) = package(purl) else {
            continue;
        };
        // One group per vulnerability: records whose keys meet, also through a third record.
        let mut groups: Vec<Merged> = Vec::new();
        for record in records {
            let fixed = match holds(&record.affected, &package) {
                Verdict::Holds(fixed) => fixed,
                Verdict::Clear => continue,
                Verdict::NotEvaluated => {
                    not_evaluated += 1;
                    continue;
                }
            };
            let keys: BTreeSet<String> = record
                .keys
                .iter()
                .filter(|key| indexable(key))
                .cloned()
                .collect();
            if keys.is_empty() {
                continue;
            }
            let (meeting, apart): (Vec<Merged>, Vec<Merged>) = groups
                .into_iter()
                .partition(|group| !group.aliases.is_disjoint(&keys));
            groups = apart;
            let mut group = meeting.into_iter().fold(Merged::default(), Merged::join);
            let (severity, cvss) = severity(record);
            group.aliases.extend(keys);
            group.rate(severity, &record.id);
            group.cvss.extend(cvss);
            group.fixed.extend(fixed);
            groups.push(group);
        }
        for group in groups {
            let covered = grype.iter().any(|matched| {
                same_package(matched, row)
                    && matched
                        .aliases
                        .iter()
                        .any(|alias| group.aliases.contains(alias))
            });
            if !covered {
                found.push(group.finding(row));
            }
        }
    }
    found.sort();
    (found, not_evaluated)
}

#[derive(Default)]
struct Merged {
    aliases: BTreeSet<String>,
    rated: Option<(Severity, String)>,
    cvss: BTreeSet<Cvss>,
    fixed: BTreeSet<String>,
}

impl Merged {
    /// Keeps the highest severity; on a tie, the record ID that sorts first.
    fn rate(&mut self, severity: Severity, record: &str) {
        let better = self.rated.as_ref().is_none_or(|(best, id)| {
            severity < *best || (severity == *best && record < id.as_str())
        });
        if better {
            self.rated = Some((severity, record.to_owned()));
        }
    }

    fn join(mut self, other: Self) -> Self {
        self.aliases.extend(other.aliases);
        if let Some((severity, record)) = other.rated {
            self.rate(severity, &record);
        }
        self.cvss.extend(other.cvss);
        self.fixed.extend(other.fixed);
        self
    }

    fn finding(self, row: &Installed) -> Finding {
        let aliases: Vec<String> = self.aliases.into_iter().collect();
        let key = key_id(&aliases).unwrap_or_default().to_owned();
        let (severity, source) = self.rated.unwrap_or((Severity::Unrated, String::new()));
        let fix_state = if self.fixed.is_empty() {
            "unknown"
        } else {
            "fixed"
        };
        Finding {
            package_id: row.purl.clone(),
            vulnerability_id: key,
            aliases,
            severity,
            severity_source: (severity != Severity::Unrated).then_some(source),
            description: None,
            package_name: row.name.clone(),
            package_version: row.version.clone(),
            package_type: row.package_type.clone(),
            purl: Some(row.purl.clone()),
            fix_state: fix_state.to_owned(),
            fix_versions: self.fixed.into_iter().collect(),
            cvss: self.cvss.into_iter().collect(),
        }
    }
}
