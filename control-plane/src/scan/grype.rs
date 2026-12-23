//! Grype's one fixed call for a stored SBOM, and the findings Armoury reads from its `--by-cve` output
//! (architecture "Aliases, key ID and severity").

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::tools;

mod cvss;

pub use cvss::{Cvss, Score};

/// The SBOM's file name in the run folder; Grype's argv names only this path.
pub const SBOM_FILE: &str = "sbom.json";
/// vulnerability_id and purl share one btree entry of at most about 2.7 kB.
const INDEXED_LIMIT: usize = 1000;
/// The longest failure reason kept: Grype's last words name its failure.
const REASON_LIMIT: usize = 500;

/// The typed severity groups (ARCH38): Grype's Unknown, or no severity, is `unrated`. Ordered from
/// the highest, so a sort puts the higher severity first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Negligible,
    Unrated,
}

impl Severity {
    /// A rated severity from Grype's word; None for Unknown, empty or another word.
    fn rated(word: Option<&str>) -> Option<Self> {
        match word?.trim().to_ascii_lowercase().as_str() {
            "critical" => Some(Self::Critical),
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            "negligible" => Some(Self::Negligible),
            _ => None,
        }
    }
}

/// One match on one package of the artifact, as `scan.findings` stores it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Finding {
    pub package_id: String,
    pub vulnerability_id: String,
    pub aliases: Vec<String>,
    pub severity: Severity,
    pub severity_source: Option<String>,
    pub description: Option<String>,
    pub package_name: String,
    pub package_version: String,
    pub package_type: String,
    pub purl: Option<String>,
    pub fix_state: String,
    pub fix_versions: Vec<String>,
    /// Each CVSS entry of the match's own record, then of its related records.
    pub cvss: Vec<Cvss>,
}

/// What one scan yields: the Grype version, the DB version it used and the findings, sorted.
#[derive(Debug)]
pub struct Scanned {
    pub grype_version: String,
    pub db_version: String,
    pub findings: Vec<Finding>,
}

#[derive(Deserialize)]
struct Document {
    #[serde(default)]
    matches: Vec<Match>,
    descriptor: Descriptor,
}

#[derive(Deserialize)]
struct Descriptor {
    version: String,
    db: Option<DbDescriptor>,
}

#[derive(Deserialize)]
struct DbDescriptor {
    status: DbStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbStatus {
    #[serde(default)]
    schema_version: String,
    #[serde(default)]
    built: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    vulnerability: Record,
    #[serde(default)]
    related_vulnerabilities: Vec<Record>,
    artifact: Package,
}

#[derive(Deserialize)]
struct Record {
    id: String,
    severity: Option<String>,
    description: Option<String>,
    fix: Option<Fix>,
    #[serde(default)]
    cvss: Vec<cvss::Reported>,
}

#[derive(Default, Deserialize)]
struct Fix {
    #[serde(default)]
    versions: Vec<String>,
    #[serde(default)]
    state: String,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    #[serde(default)]
    version: String,
    #[serde(rename = "type", default)]
    package_type: String,
    purl: Option<String>,
}

/// Grype's argv and its whole environment: only the run folder and the DB folder vary, so no API
/// field, artifact value or configuration file can change the scan.
pub fn grype_call(folder: &Path, db: &Path) -> (Vec<String>, Vec<(String, String)>) {
    let sbom = format!("sbom:{}", folder.join(SBOM_FILE).display());
    let args = [sbom.as_str(), "-o", "json", "--by-cve"]
        .map(str::to_owned)
        .to_vec();
    let home = folder.display().to_string();
    let env = [
        ("HOME", home.clone()),
        ("TMPDIR", home),
        ("GRYPE_DB_CACHE_DIR", db.display().to_string()),
        ("GRYPE_DB_AUTO_UPDATE", "false".to_owned()),
        ("GRYPE_CHECK_FOR_APP_UPDATE", "false".to_owned()),
        ("GRYPE_DB_VALIDATE_AGE", "false".to_owned()),
        // The import checked the DB; hashing 3.8 GB again was the fixed cost of each scan (Story 4.15).
        ("GRYPE_DB_VALIDATE_BY_HASH_ON_START", "false".to_owned()),
        // The workers use the CPUs; one thread and fewer collections per run gave the best throughput.
        ("GOMAXPROCS", "1".to_owned()),
        ("GOGC", "400".to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    (args, env)
}

/// The Grype version, its DB version and the findings of a `-o json --by-cve` document.
pub fn parse(bytes: &[u8]) -> Result<Scanned, serde_json::Error> {
    let document: Document = serde_json::from_slice(bytes)?;
    let grype_version = document.descriptor.version.trim().to_owned();
    let db_version = document
        .descriptor
        .db
        .map(|db| format!("{}_{}", db.status.schema_version, db.status.built))
        .unwrap_or_default();
    if grype_version.is_empty() || db_version.len() < 3 {
        return Err(serde::de::Error::custom(
            "the output names no Grype version or DB (descriptor.version, descriptor.db.status)",
        ));
    }
    let matches = document.matches.len();
    let mut findings: Vec<Finding> = document.matches.into_iter().filter_map(finding).collect();
    if findings.len() < matches {
        let dropped = matches - findings.len();
        tracing::warn!(
            dropped,
            "Grype matches without a usable key ID or package ID were dropped"
        );
    }
    // The record that wins a duplicate pair sorts first, so the result is independent of Grype's order.
    findings.sort_by(|a, b| {
        (
            &a.vulnerability_id,
            &a.package_id,
            a.severity,
            &a.severity_source,
        )
            .cmp(&(
                &b.vulnerability_id,
                &b.package_id,
                b.severity,
                &b.severity_source,
            ))
            .then_with(|| a.cmp(b))
    });
    findings.dedup_by(|other, kept| {
        let duplicate =
            kept.vulnerability_id == other.vulnerability_id && kept.package_id == other.package_id;
        if duplicate {
            merge(kept, other);
        }
        duplicate
    });
    Ok(Scanned {
        grype_version,
        db_version,
        findings,
    })
}

/// Adds a duplicate match's aliases and fix versions to the kept one; the rest is the kept record's.
fn merge(kept: &mut Finding, other: &mut Finding) {
    kept.aliases.append(&mut other.aliases);
    kept.aliases.sort();
    kept.aliases.dedup();
    kept.fix_versions.append(&mut other.fix_versions);
    kept.fix_versions.sort();
    kept.fix_versions.dedup();
}

/// The finding of one match; None when it has no usable key ID or package ID.
fn finding(found: Match) -> Option<Finding> {
    let key = clean(&found.vulnerability.id);
    let package_id = clean(&found.artifact.id);
    if !indexable(&key) || !indexable(&package_id) {
        return None;
    }
    let related = &found.related_vulnerabilities;
    let mut aliases: Vec<String> = related
        .iter()
        .map(|record| clean(&record.id))
        .filter(|id| indexable(id))
        .chain([key.clone()])
        .collect();
    aliases.sort();
    aliases.dedup();
    // N10: the match's own record first, then the first related record that has the value.
    let records = || std::iter::once(&found.vulnerability).chain(related);
    let (severity, severity_source) = records()
        .find_map(|record| {
            Severity::rated(record.severity.as_deref()).map(|rated| (rated, clean(&record.id)))
        })
        .map_or((Severity::Unrated, None), |(rated, id)| (rated, Some(id)));
    let description = records()
        .filter_map(|record| record.description.as_deref())
        .map(clean)
        .find(|text| !text.trim().is_empty());
    let cvss = cvss::entries(
        records().map(|record| (record.id.as_str(), record.cvss.as_slice())),
        clean,
    );
    let fix = found.vulnerability.fix.unwrap_or_default();
    let package = found.artifact;
    Some(Finding {
        package_id,
        vulnerability_id: key,
        aliases,
        severity,
        severity_source,
        description,
        package_name: clean(&package.name),
        package_version: clean(&package.version),
        package_type: clean(&package.package_type),
        purl: package
            .purl
            .as_deref()
            .map(clean)
            .filter(|purl| indexable(purl)),
        fix_state: clean(&fix.state),
        fix_versions: fix.versions.iter().map(|version| clean(version)).collect(),
        cvss,
    })
}

/// Postgres text and jsonb refuse a NUL byte.
fn clean(value: &str) -> String {
    value.replace('\0', "")
}

pub(super) fn indexable(value: &str) -> bool {
    !value.is_empty() && value.len() <= INDEXED_LIMIT
}

/// A Grype failure whose stderr is the same on every attempt with the same cause, cut to its last
/// 500 bytes; Grype gets no secret, so nothing else is redacted.
pub fn redact(error: tools::Error, folder: &Path) -> tools::Error {
    match error {
        tools::Error::Exit { code, stderr } => tools::Error::Exit {
            code,
            stderr: tail(&clean(&tools::steady(&stderr, folder)), REASON_LIMIT).to_owned(),
        },
        other => other,
    }
}

/// The last `limit` bytes of `text`, from a character boundary.
pub fn tail(text: &str, limit: usize) -> &str {
    let start = (text.len().saturating_sub(limit)..=text.len())
        .find(|at| text.is_char_boundary(*at))
        .unwrap_or(text.len());
    text.get(start..).unwrap_or_default()
}

#[cfg(test)]
mod tests;
