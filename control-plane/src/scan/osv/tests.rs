//! Unit tests of the OSV evaluation: the severity, the merge into one finding and what is not evaluated.

use serde_json::{Value, json};

use super::{
    merge::{Candidate, Installed, Matched, findings, key_id},
    severity::severity,
};
use crate::{
    enrichment::osv::{Affected, Package as Named, Severity as Rated},
    scan::grype::Severity,
};

const SEVERE: &str = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H";

fn range(kind: &str, events: Value) -> Value {
    json!({ "type": kind, "events": events })
}

fn record(id: &str, keys: &[&str], severity: &[(&str, &str)], affected: Value) -> Candidate {
    Candidate {
        id: id.to_owned(),
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        severity: severity
            .iter()
            .map(|(kind, score)| Rated {
                kind: (*kind).to_owned(),
                score: (*score).to_owned(),
            })
            .collect(),
        affected: serde_json::from_value(affected).unwrap(),
    }
}

/// `lib` in `ecosystem` with one range.
fn npm_lib(range: Value) -> Value {
    json!([{ "package": { "ecosystem": "npm", "name": "lib" }, "ranges": [range] }])
}

fn installed(purl: &str, name: &str, version: &str, kind: &str) -> Installed {
    Installed {
        purl: purl.to_owned(),
        name: name.to_owned(),
        version: version.to_owned(),
        package_type: kind.to_owned(),
    }
}

fn below_101() -> Value {
    range(
        "SEMVER",
        json!([{ "introduced": "0" }, { "fixed": "1.0.1" }]),
    )
}

#[test]
fn severity_comes_from_cvss_then_ubuntu_then_the_database_word_then_the_mal_id() {
    let v4 = "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:L/VI:N/VA:N/SC:N/SI:N/SA:N";
    let v2 = "AV:N/AC:L/Au:N/C:P/I:P/A:P";
    let rated = |entries: &[(&str, &str)]| severity(&record("R", &["R"], entries, json!([])));
    let (group, cvss) = rated(&[("CVSS_V3", SEVERE), ("CVSS_V4", v4), ("Ubuntu", "critical")]);
    assert_eq!(group, Severity::Medium, "{cvss:?}");
    assert_eq!(cvss.len(), 2);
    assert!(
        cvss.iter()
            .all(|entry| entry.source.as_deref() == Some("osv") && entry.record == "R")
    );
    assert_eq!(
        rated(&[("CVSS_V2", v2), ("CVSS_V3", SEVERE)]).0,
        Severity::Critical
    );
    assert_eq!(rated(&[("CVSS_V2", v2)]).0, Severity::High);
    assert_eq!(
        rated(&[("CVSS_V3", "not a vector"), ("Ubuntu", "Low")]).0,
        Severity::Low
    );
    assert_eq!(rated(&[("Ubuntu", "untriaged")]).0, Severity::Unrated);
    assert_eq!(rated(&[]), (Severity::Unrated, vec![]));
    let word = |text| ("database_specific", text);
    for (text, expected) in [
        ("CRITICAL", Severity::Critical),
        ("HIGH", Severity::High),
        ("MODERATE", Severity::Medium),
        ("medium", Severity::Medium),
        ("Low", Severity::Low),
        ("negligible", Severity::Negligible),
        ("SEVERE", Severity::Unrated),
    ] {
        assert_eq!(rated(&[word(text)]), (expected, vec![]), "{text}");
    }
    assert_eq!(
        rated(&[word("LOW"), ("CVSS_V3", SEVERE)]).0,
        Severity::Critical
    );
    assert_eq!(
        rated(&[word("CRITICAL"), ("Ubuntu", "low")]).0,
        Severity::Low
    );
    let malicious = |entries: &[(&str, &str)]| {
        severity(&record("MAL-2026-1", &["MAL-2026-1"], entries, json!([]))).0
    };
    assert_eq!(malicious(&[]), Severity::Critical);
    assert_eq!(malicious(&[word("SEVERE")]), Severity::Critical);
    assert_eq!(malicious(&[word("LOW")]), Severity::Low);
}

#[test]
fn records_that_alias_each_other_give_one_finding_with_the_cve_key() {
    assert_eq!(key_id(&["CVE-1".into(), "GHSA-x".into()]), Some("CVE-1"));
    assert_eq!(key_id(&["GHSA-x".into(), "PYSEC-y".into()]), Some("GHSA-x"));
    let lib = [installed("pkg:npm/lib@1.0.0", "lib", "1.0.0", "npm")];
    let ghsa = record(
        "GHSA-x",
        &["CVE-1", "GHSA-x"],
        &[("CVSS_V3", SEVERE)],
        npm_lib(below_101()),
    );
    let other = record(
        "OSV-z",
        &["CVE-1", "OSV-z"],
        &[("Ubuntu", "low")],
        npm_lib(below_101()),
    );
    let (found, not_evaluated) = findings(&lib, &[ghsa, other], &[]);
    assert_eq!((found.len(), not_evaluated), (1, 0));
    let finding = &found[0];
    assert_eq!(finding.vulnerability_id, "CVE-1");
    assert_eq!(finding.aliases, ["CVE-1", "GHSA-x", "OSV-z"]);
    assert_eq!(
        (finding.severity, finding.severity_source.as_deref()),
        (Severity::Critical, Some("GHSA-x"))
    );
    assert_eq!(
        (finding.fix_state.as_str(), finding.fix_versions.as_slice()),
        ("fixed", ["1.0.1".to_owned()].as_slice())
    );
    assert_eq!(
        (finding.package_id.as_str(), finding.purl.as_deref()),
        ("pkg:npm/lib@1.0.0", Some("pkg:npm/lib@1.0.0"))
    );
    assert_eq!(finding.description, None);
    // Only one record lists the CVE, and a third joins two disjoint ones: still one finding.
    let rated = |id: &str, keys: &[&str]| record(id, keys, &[], npm_lib(below_101()));
    let chained = [
        rated("GHSA-x", &["CVE-1", "GHSA-x"]),
        rated("OSV-9", &["OSV-9", "PYSEC-2"]),
        rated("PYSEC-2", &["GHSA-x", "PYSEC-2"]),
    ];
    let (found, _) = findings(&lib, &chained, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].vulnerability_id, "CVE-1");
    assert_eq!(found[0].aliases, ["CVE-1", "GHSA-x", "OSV-9", "PYSEC-2"]);
    // A Grype finding on the same package with any alias of the record makes none.
    let grype = Matched {
        purl: Some("pkg:npm/lib@1.0.0".to_owned()),
        package_name: "lib".to_owned(),
        package_version: "1.0.0".to_owned(),
        package_type: "npm".to_owned(),
        aliases: vec!["GHSA-x".to_owned()],
    };
    let ghsa = record("GHSA-x", &["CVE-1", "GHSA-x"], &[], npm_lib(below_101()));
    assert!(
        findings(
            &lib,
            std::slice::from_ref(&ghsa),
            std::slice::from_ref(&grype)
        )
        .0
        .is_empty()
    );
    let elsewhere = Matched {
        purl: Some("pkg:npm/other@1.0.0".to_owned()),
        ..grype
    };
    assert_eq!(findings(&lib, &[ghsa], &[elsewhere]).0.len(), 1);
}

#[test]
fn out_of_v1_ranges_and_unparsed_versions_are_not_evaluated() {
    let git = range("GIT", json!([{ "introduced": "abc" }, { "fixed": "def" }]));
    let maven = json!([{ "package": { "ecosystem": "Maven", "name": "org.acme:lib" },
        "ranges": [range("ECOSYSTEM", json!([{ "introduced": "0" }, { "fixed": "2.0" }]))] }]);
    let packages = [
        installed(
            "pkg:maven/org.acme/lib@latest",
            "lib",
            "latest",
            "java-archive",
        ),
        installed("pkg:npm/lib@latest", "lib", "latest", "npm"),
        installed("pkg:npm/gitlib@1.0.0", "gitlib", "1.0.0", "npm"),
    ];
    let gitlib = json!([{ "package": { "ecosystem": "npm", "name": "gitlib" }, "ranges": [git] }]);
    let records = [
        record("MAVEN-1", &["MAVEN-1"], &[], maven),
        record("GHSA-x", &["GHSA-x"], &[], npm_lib(below_101())),
        record("GIT-1", &["GIT-1"], &[], gitlib),
    ];
    assert_eq!(findings(&packages, &records, &[]), (vec![], 3));
    // Only a `versions` list (not stored) is not evaluated either.
    let listed = Affected {
        package: Some(Named {
            ecosystem: "npm".to_owned(),
            name: "lib".to_owned(),
            purl: None,
        }),
        ranges: None,
    };
    let only_listed = Candidate {
        affected: vec![listed],
        ..record("V-1", &["V-1"], &[], json!([]))
    };
    let lib = [installed("pkg:npm/lib@1.0.0", "lib", "1.0.0", "npm")];
    assert_eq!(findings(&lib, &[only_listed], &[]), (vec![], 1));
}

#[test]
fn each_other_language_package_is_evaluated_and_no_distribution_package_is() {
    // (purl, the ecosystem and name of a record that holds its version, findings)
    let cases = [
        ("pkg:maven/org.acme/lib@1.0", "Maven", "org.acme:lib", 1),
        ("pkg:nuget/Acme.Lib@1.0.0", "NuGet", "acme.lib", 1),
        ("pkg:gem/lib@1.0.0", "RubyGems", "lib", 1),
        ("pkg:composer/acme/lib@1.0.0", "Packagist", "acme/lib", 1),
        (
            "pkg:composer/drupal/lib@1.0.0",
            "Packagist:https://packages.drupal.org/8",
            "drupal/lib",
            1,
        ),
        (
            "pkg:deb/debian/lib@1.0-1?distro=debian-12",
            "Debian:12",
            "lib",
            0,
        ),
        (
            "pkg:rpm/redhat/lib@1.0-1.el9?distro=rhel-9.3",
            "Red Hat",
            "lib",
            0,
        ),
        (
            "pkg:apk/alpine/lib@1.0-r0?distro=alpine-3.19.1",
            "Alpine:v3.19",
            "lib",
            0,
        ),
    ];
    for (purl, ecosystem, name, expected) in cases {
        let affected = json!([{ "package": { "ecosystem": ecosystem, "name": name },
            "ranges": [range("ECOSYSTEM", json!([{ "introduced": "0" }, { "fixed": "2.0" }]))] }]);
        let packages = [installed(purl, "lib", "1.0", "any")];
        let records = [record("MAL-1", &["MAL-1"], &[], affected)];
        let (found, not_evaluated) = findings(&packages, &records, &[]);
        assert_eq!((found.len(), not_evaluated), (expected, 0), "{purl}");
        for finding in found {
            assert_eq!(
                (finding.severity, finding.severity_source.as_deref()),
                (Severity::Critical, Some("MAL-1")),
                "{purl}"
            );
            assert_eq!(finding.fix_versions, ["2.0"], "{purl}");
        }
    }
}
