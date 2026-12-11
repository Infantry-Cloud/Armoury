//! Unit tests of Grype's output: key ID, aliases, typed severity and its source, cut from a real run.

use serde_json::{Value, json};

use super::*;

/// A real Grype 0.122.1 `--by-cve` run on a stored SBOM (podinfo), cut to five matches.
const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/grype-scan.json");

fn finding_of<'a>(scanned: &'a Scanned, id: &str, package: &str) -> &'a Finding {
    scanned
        .findings
        .iter()
        .find(|each| each.vulnerability_id == id && each.package_name == package)
        .unwrap_or_else(|| panic!("no {id} on {package}: {:?}", scanned.findings))
}

/// A document with one match: `own` is the match's severity, `related` the related records.
fn one_match(own: Value, related: Value) -> Vec<u8> {
    json!({
        "descriptor": { "version": "0.122.1", "db": { "status": {
            "schemaVersion": "v6.1.10", "built": "2026-12-05T06:20:24Z" } } },
        "matches": [{
            "vulnerability": { "id": "CVE-2026-0001", "severity": own, "fix": { "state": "not-fixed" } },
            "relatedVulnerabilities": related,
            "artifact": { "id": "p1", "name": "glob", "version": "10.4.2", "type": "npm",
                "purl": "pkg:npm/glob@10.4.2" }
        }]
    })
    .to_string()
    .into_bytes()
}

#[test]
fn the_fixture_gives_the_grype_and_db_versions_and_sorted_findings() {
    let scanned = parse(FIXTURE).unwrap();
    assert_eq!(scanned.grype_version, "0.122.1");
    assert_eq!(scanned.db_version, "v6.1.10_2026-12-05T06:20:24Z");
    let keys: Vec<(&str, &str)> = scanned
        .findings
        .iter()
        .map(|each| (each.vulnerability_id.as_str(), each.package_id.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("CVE-2023-44487", "a6a873315d9ad305"),
            ("CVE-2023-44487", "e5ace0d1505b4d49"),
            ("CVE-2023-45288", "d7376e74ee8f24e3"),
            ("CVE-2025-60876", "85af7009a405e50a"),
            ("GHSA-hrxh-6v49-42gf", "ba91b380125762aa"),
        ]
    );
    let busybox = finding_of(&scanned, "CVE-2025-60876", "busybox");
    assert_eq!(
        busybox.purl.as_deref(),
        Some("pkg:apk/alpine/busybox@1.36.1-r2?arch=x86_64&distro=alpine-3.18.3")
    );
    assert_eq!(
        (busybox.fix_state.as_str(), busybox.fix_versions.len()),
        ("", 0)
    );
    let stdlib = finding_of(&scanned, "CVE-2023-45288", "stdlib");
    assert_eq!(stdlib.fix_state, "fixed");
    assert_eq!(stdlib.fix_versions, ["1.21.9", "1.22.2"]);
    // The same output parses to the same findings (AC 8).
    assert_eq!(parse(FIXTURE).unwrap().findings, scanned.findings);
}

#[test]
fn aliases_are_the_key_and_the_related_ids_sorted() {
    let scanned = parse(FIXTURE).unwrap();
    let net = finding_of(&scanned, "CVE-2023-44487", "golang.org/x/net");
    assert_eq!(net.aliases, ["CVE-2023-44487", "GHSA-qppj-fm5r-hxr3"]);
    let stdlib = finding_of(&scanned, "CVE-2023-45288", "stdlib");
    assert_eq!(stdlib.aliases, ["CVE-2023-45288", "GO-2024-2687"]);
    // A related record with the key's own ID (NVD's) adds no duplicate.
    let nghttp2 = finding_of(&scanned, "CVE-2023-44487", "nghttp2-libs");
    assert_eq!(nghttp2.aliases, ["CVE-2023-44487"]);
    // N10: the alpine record has no description, so the related NVD record gives it.
    assert!(nghttp2.description.is_some());
}

#[test]
fn a_ghsa_without_a_cve_keeps_its_own_id() {
    let scanned = parse(FIXTURE).unwrap();
    let grpc = finding_of(&scanned, "GHSA-hrxh-6v49-42gf", "google.golang.org/grpc");
    assert_eq!(grpc.aliases, ["GHSA-hrxh-6v49-42gf"]);
    assert_eq!(grpc.severity, Severity::High);
    assert_eq!(grpc.severity_source.as_deref(), Some("GHSA-hrxh-6v49-42gf"));
}

#[test]
fn severities_map_to_the_typed_groups() {
    for (word, severity) in [
        ("Critical", Severity::Critical),
        ("High", Severity::High),
        ("Medium", Severity::Medium),
        ("Low", Severity::Low),
        ("Negligible", Severity::Negligible),
        ("Unknown", Severity::Unrated),
        ("", Severity::Unrated),
    ] {
        let scanned = parse(&one_match(json!(word), json!([]))).unwrap();
        let finding = &scanned.findings[0];
        assert_eq!(finding.severity, severity, "{word:?}");
        let source = (severity != Severity::Unrated).then(|| "CVE-2026-0001".to_owned());
        assert_eq!(finding.severity_source, source, "{word:?}");
    }
    let missing = parse(&one_match(Value::Null, json!([]))).unwrap();
    assert_eq!(missing.findings[0].severity, Severity::Unrated);
    let typed: Vec<Value> = [Severity::Negligible, Severity::Unrated]
        .iter()
        .map(|each| serde_json::to_value(each).unwrap())
        .collect();
    assert_eq!(typed, [json!("negligible"), json!("unrated")]);
}

#[test]
fn an_unknown_severity_takes_the_first_rated_related_record() {
    let related = json!([
        { "id": "GHSA-aaaa-bbbb-cccc", "severity": "Unknown" },
        { "id": "GHSA-xxxx-yyyy-zzzz", "severity": "High", "description": "A ReDoS." },
        { "id": "CVE-2026-0002", "severity": "Low" }
    ]);
    let scanned = parse(&one_match(json!("Unknown"), related)).unwrap();
    let finding = &scanned.findings[0];
    assert_eq!(finding.severity, Severity::High);
    assert_eq!(
        finding.severity_source.as_deref(),
        Some("GHSA-xxxx-yyyy-zzzz")
    );
    assert_eq!(finding.description.as_deref(), Some("A ReDoS."));
    assert_eq!(
        finding.aliases,
        [
            "CVE-2026-0001",
            "CVE-2026-0002",
            "GHSA-aaaa-bbbb-cccc",
            "GHSA-xxxx-yyyy-zzzz"
        ]
    );
    let none_rated = json!([{ "id": "GHSA-aaaa-bbbb-cccc", "severity": "" }]);
    let unrated = parse(&one_match(json!("Unknown"), none_rated)).unwrap();
    assert_eq!(unrated.findings[0].severity, Severity::Unrated);
    assert_eq!(unrated.findings[0].severity_source, None);
}

#[test]
fn unusable_matches_drop_and_duplicates_merge_in_any_order() {
    let long = "x".repeat(1001);
    let package = |id: &str, purl: &str| json!({ "id": id, "name": "glob", "version": "1", "type": "npm", "purl": purl });
    let duplicate = |severity: &str, fix: &str, related: &str| {
        json!({
            "vulnerability": { "id": "CVE-2026-0001", "severity": severity, "description": severity,
                "fix": { "state": severity, "versions": [fix] } },
            "relatedVulnerabilities": [{ "id": related }],
            "artifact": package("p1", "pkg:npm/glob@1")
        })
    };
    let mut matches = vec![
        json!({ "vulnerability": { "id": "CVE-2026-\u{0}0002", "severity": "Medium" },
            "artifact": package("p\u{0}2", &format!("pkg:npm/{long}")) }),
        json!({ "vulnerability": { "id": long }, "artifact": package("p3", "") }),
        json!({ "vulnerability": { "id": "" }, "artifact": package("p4", "") }),
        json!({ "vulnerability": { "id": "CVE-2026-0005" }, "artifact": package("", "") }),
        json!({ "vulnerability": { "id": "CVE-2026-0006" }, "artifact": package(&long, "") }),
        duplicate("Low", "2.0", "GHSA-bbbb-bbbb-bbbb"),
        duplicate("High", "1.5", "GHSA-aaaa-aaaa-aaaa"),
    ];
    let document = |matches: &[Value]| {
        json!({
            "descriptor": { "version": "0.122.1", "db": { "status": {
                "schemaVersion": "v6.1.10", "built": "2026-12-05T06:20:24Z" } } },
            "matches": matches
        })
        .to_string()
        .into_bytes()
    };
    let scanned = parse(&document(&matches)).unwrap();
    matches.reverse();
    assert_eq!(
        parse(&document(&matches)).unwrap().findings,
        scanned.findings
    );

    let keys: Vec<(&str, &str)> = scanned
        .findings
        .iter()
        .map(|each| (each.vulnerability_id.as_str(), each.package_id.as_str()))
        .collect();
    assert_eq!(keys, [("CVE-2026-0001", "p1"), ("CVE-2026-0002", "p2")]);
    let merged = &scanned.findings[0];
    assert_eq!(
        merged.aliases,
        [
            "CVE-2026-0001",
            "GHSA-aaaa-aaaa-aaaa",
            "GHSA-bbbb-bbbb-bbbb"
        ]
    );
    assert_eq!(
        (merged.severity, merged.severity_source.as_deref()),
        (Severity::High, Some("CVE-2026-0001"))
    );
    assert_eq!(
        (merged.description.as_deref(), merged.fix_state.as_str()),
        (Some("High"), "High")
    );
    assert_eq!(merged.fix_versions, ["1.5", "2.0"]);
    assert_eq!(
        scanned.findings[1].purl, None,
        "an over-long purl is not stored"
    );
}

#[test]
fn an_output_without_its_versions_is_refused() {
    let without_db = json!({ "descriptor": { "version": "0.122.1" }, "matches": [] });
    assert!(parse(without_db.to_string().as_bytes()).is_err());
    assert!(parse(b"not json").is_err());
}

#[test]
fn a_failure_reason_is_steady_and_at_most_500_bytes() {
    let folder = Path::new("/tmp/armoury-grype-0193");
    let stderr = format!(
        "{}\n[0002] ERROR failed to load SBOM {}/sbom.json: unexpected EOF\n",
        "x".repeat(600),
        folder.display()
    );
    let tools::Error::Exit { stderr, .. } = redact(
        tools::Error::Exit {
            code: Some(1),
            stderr,
        },
        folder,
    ) else {
        panic!("an exit error stays one");
    };
    assert!(stderr.len() <= 500, "{}", stderr.len());
    assert!(
        stderr.ends_with("ERROR failed to load SBOM <run folder>/sbom.json: unexpected EOF\n"),
        "{stderr}"
    );
    assert_eq!(tail("ééé", 3), "é", "a cut keeps whole characters");
    let tools::Error::Exit { stderr, .. } = redact(
        tools::Error::Exit {
            code: Some(1),
            stderr: "bad\0 byte".to_owned(),
        },
        folder,
    ) else {
        panic!("an exit error stays one");
    };
    assert_eq!(stderr, "bad byte", "Postgres refuses a NUL byte");
}

#[test]
fn cvss_comes_from_the_own_record_then_the_related_ones() {
    let scanned = parse(FIXTURE).unwrap();
    let grpc = finding_of(&scanned, "GHSA-hrxh-6v49-42gf", "google.golang.org/grpc");
    let entry = |record: &str, source: Option<&str>, version: &str, vector: &str, score| Cvss {
        record: record.to_owned(),
        source: source.map(str::to_owned),
        version: version.to_owned(),
        vector: vector.to_owned(),
        base_score: cvss::Score(score),
    };
    let grpc_vector = "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:H/VA:H/SC:N/SI:N/SA:N";
    assert_eq!(
        grpc.cvss,
        [entry("GHSA-hrxh-6v49-42gf", None, "4.0", grpc_vector, 8.8)]
    );
    let stdlib = finding_of(&scanned, "CVE-2023-45288", "stdlib");
    let records: Vec<(&str, Option<&str>)> = stdlib
        .cvss
        .iter()
        .map(|cvss| (cvss.record.as_str(), cvss.source.as_deref()))
        .collect();
    let nvd = Some("134c704f-9b21-4f2e-91b3-4a467353bcc0");
    assert_eq!(records, [("CVE-2023-45288", nvd), ("GO-2024-2687", nvd)]);
    let stored = serde_json::to_value(&grpc.cvss).unwrap();
    assert_eq!(
        stored,
        json!([{ "record": "GHSA-hrxh-6v49-42gf", "version": "4.0", "vector": grpc_vector,
            "base_score": 8.8 }]),
        "no source key when the record names nobody"
    );
    // An entry without a vector or a score is dropped.
    let partial = json!({ "id": "CVE-2026-0001", "cvss": [{ "version": "3.1", "vector": "",
        "metrics": { "baseScore": 5.0 } }, { "version": "3.1", "vector": "CVSS:3.1/AV:N",
        "metrics": {} }] });
    let scanned = parse(&one_match(json!("High"), json!([partial]))).unwrap();
    assert_eq!(scanned.findings[0].cvss, []);
}
