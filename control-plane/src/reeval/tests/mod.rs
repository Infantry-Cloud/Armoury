//! The equivalence test (FR6): over a fixture fleet and two model DBs, re-matching only what the
//! delta selects gives the findings of a full rescan. Each package states by hand the names Grype
//! 0.122.1 matches it on (`grype/db/v6/name`, the distro upstream, CPEs, Root.io variants), so the
//! oracle shares no code with the match keys and diff reading under test.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::delta::{Delta, parse};
use crate::inventory::package_keys;
use fleet::fleet;

mod fleet;

/// One SBOM package as Syft lists it, and the (ecosystem, name) pairs Grype matches it on.
pub(super) struct Package {
    name: &'static str,
    purl: Option<&'static str>,
    cpes: &'static [&'static str],
    /// The Java names Syft's metadata gives (`<pom groupId>:<artifactId | manifest Name>`).
    java: &'static [&'static str],
    grype: &'static [(&'static str, &'static str)],
}

/// A vulnerability record of a model DB: the package it matches and what a finding shows.
#[derive(Clone, PartialEq)]
struct Record {
    ecosystem: &'static str,
    package: &'static str,
    id: &'static str,
    cve: Option<&'static str>,
    severity: &'static str,
}

/// A package's added and removed record IDs in the model diff.
type Changed = (Vec<Value>, Vec<Value>);

/// A finding: key ID, package, aliases and severity.
type Finding = (String, &'static str, Vec<String>, &'static str);

/// The model matcher: each record whose (ecosystem, name) is one Grype matches the package on.
fn findings(sbom: &[Package], db: &[Record]) -> BTreeSet<Finding> {
    let mut found = BTreeSet::new();
    for package in sbom {
        for record in db {
            if package.grype.contains(&(record.ecosystem, record.package)) {
                let key = record.cve.unwrap_or(record.id).to_owned();
                let mut aliases: Vec<String> = [Some(record.id), record.cve]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned)
                    .collect();
                aliases.sort();
                aliases.dedup();
                found.insert((key, package.name, aliases, record.severity));
            }
        }
    }
    found
}

/// The model diff, in Grype's shape: packages whose matching records were added or removed, and
/// the records added, modified (any field, a severity too) or removed.
fn diff(before: &[Record], after: &[Record]) -> Value {
    let mut packages: BTreeMap<(&str, &str), Changed> = BTreeMap::new();
    let id = |record: &Record| json!({ "provider": "model", "id": record.id });
    let same = |a: &Record, b: &Record| a.id == b.id && a.package == b.package;
    for record in after {
        if !before.iter().any(|old| same(old, record)) {
            let entry = packages.entry((record.ecosystem, record.package));
            entry.or_default().0.push(id(record));
        }
    }
    for record in before {
        if !after.iter().any(|new| same(new, record)) {
            let entry = packages.entry((record.ecosystem, record.package));
            entry.or_default().1.push(id(record));
        }
    }
    let packages: Vec<Value> = packages
        .into_iter()
        .map(|((ecosystem, name), (added, removed))| {
            let cpe = (ecosystem == "cpe")
                .then(|| format!("cpe:2.3:a:*:{}:*:*:*:*:*:*:*:*", name.replace('.', "\\.")));
            json!({ "ecosystem": ecosystem, "name": name, "cpe": cpe.unwrap_or_default(),
                "vulnerabilities": { "added": added, "removed": removed } })
        })
        .collect();
    let ids = |from: &[Record], keep: &dyn Fn(&Record) -> bool| -> Vec<Value> {
        from.iter().filter(|record| keep(record)).map(id).collect()
    };
    let added = ids(after, &|new| !before.iter().any(|old| old.id == new.id));
    let removed = ids(before, &|old| !after.iter().any(|new| new.id == old.id));
    let modified = ids(after, &|new| {
        before.iter().any(|old| old.id == new.id && old != new)
    });
    json!({ "schema": "anchore.io/schema/grype/db-diff/json/0.6.0/results", "databases": {},
        "packages": packages,
        "vulnerabilities": { "added": added, "modified": modified, "removed": removed } })
}

/// The selection of `reeval::store` on one SBOM: a match key or a finding alias the delta names.
fn selected(sbom: &[Package], findings: &BTreeSet<Finding>, delta: &Delta) -> bool {
    let mut keys = BTreeSet::new();
    for package in sbom {
        let cpes: Vec<String> = package.cpes.iter().map(|cpe| (*cpe).to_owned()).collect();
        let java: Vec<String> = package.java.iter().map(|name| (*name).to_owned()).collect();
        package_keys(package.name, package.purl, &cpes, &java, &mut keys);
    }
    keys.iter().any(|key| delta.keys.contains(key))
        || findings
            .iter()
            .flat_map(|(_, _, aliases, _)| aliases)
            .any(|alias| delta.ids.contains(alias))
}

const fn record(
    ecosystem: &'static str,
    package: &'static str,
    id: &'static str,
    cve: Option<&'static str>,
    severity: &'static str,
) -> Record {
    Record {
        ecosystem,
        package,
        id,
        cve,
        severity,
    }
}

#[test]
fn delta_and_full_rescan_give_the_same_findings() {
    let before = vec![
        record(
            "rpm",
            "openssl",
            "RHSA-2026:0001",
            Some("CVE-2026-1000"),
            "high",
        ),
        record(
            "npm",
            "@babel/core",
            "GHSA-aaaa-bbbb-cccc",
            Some("CVE-2026-2000"),
            "medium",
        ),
        record("deb", "zlib", "CVE-2022-37434", None, "critical"),
    ];
    let after = vec![
        // The rpm record is withdrawn; the npm one only changes its severity.
        record(
            "npm",
            "@babel/core",
            "GHSA-aaaa-bbbb-cccc",
            Some("CVE-2026-2000"),
            "high",
        ),
        record("deb", "zlib", "CVE-2022-37434", None, "critical"),
        record("deb", "openssl", "CVE-2026-3000", None, "high"),
        record(
            "java-archive",
            "org.apache.logging.log4j:log4j-core",
            "GHSA-jfh8-c2jp-5v3q",
            Some("CVE-2021-44228"),
            "critical",
        ),
        record(
            "java-archive",
            "org.springframework:Spring Core",
            "GHSA-ssss-pppp-cccc",
            None,
            "high",
        ),
        record(
            "go-module",
            "google.golang.org/grpc",
            "GHSA-hrxh-6v49-42gf",
            None,
            "high",
        ),
        record("python", "pillow", "GHSA-pppp-qqqq-rrrr", None, "low"),
        record("cpe", "node.js", "CVE-2026-4000", None, "medium"),
        record("apk", "rootio-curl", "CVE-2026-5000", None, "high"),
    ];
    let delta = parse(diff(&before, &after).to_string().as_bytes()).unwrap();
    let mut selection = Vec::new();
    for (name, package) in fleet() {
        let sbom = [package];
        let old = findings(&sbom, &before);
        let full = findings(&sbom, &after);
        let chosen = selected(&sbom, &old, &delta);
        let delta_result = if chosen { full.clone() } else { old };
        assert_eq!(
            delta_result, full,
            "{name}: the delta must not miss a change"
        );
        if chosen {
            selection.push(name);
        }
    }
    assert_eq!(
        selection,
        [
            "deb",
            "rpm",
            "java",
            "java metadata",
            "npm",
            "go",
            "python",
            "binary",
            "root.io"
        ],
        "the delta selects work: unaffected software is not rescanned"
    );
}
