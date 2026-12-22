//! The OSV checks: a record's projection and each refusal, purls as queries, the query answer and the
//! full mirror's zip.

use std::io::{Cursor, Write};

use serde_json::{Value, json};

use super::*;

fn record() -> Value {
    json!({
        "schema_version": "1.6.0",
        "id": "GHSA-hrxh-6v49-42gf",
        "modified": "2026-12-10T08:15:30.123456789Z",
        "published": "2023-10-25T21:17:37Z",
        "aliases": ["CVE-2026-0042", "GHSA-hrxh-6v49-42gf"],
        "upstream": ["CVE-2025-0001"],
        "summary": "gRPC-Go HTTP/2 Rapid Reset vulnerability",
        "details": "Impact. More.",
        "severity": [{ "type": "CVSS_V3", "score": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H" }],
        "affected": [{
            "package": { "ecosystem": "Go", "name": "google.golang.org/grpc", "purl": "pkg:golang/google.golang.org/grpc" },
            "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "1.56.3" }] }],
            "versions": ["1.0.0", "1.1.0"],
            "database_specific": { "source": "x" }
        }]
    })
}

#[test]
fn a_severity_without_a_type_is_dropped_and_the_record_kept() {
    let mut doc = record();
    doc["severity"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "score": "medium" }));
    let parsed = parse("x.json", doc.to_string().as_bytes()).unwrap();
    assert_eq!(parsed.severity.len(), 1);
    assert_eq!(parsed.severity[0].kind, "CVSS_V3");
}

#[test]
fn the_word_of_database_specific_is_stored_as_a_severity_and_no_other_shape_refuses_the_record() {
    let stored = |specific: Value| {
        let mut doc = record();
        doc["database_specific"] = specific;
        let parsed = parse("x.json", doc.to_string().as_bytes()).unwrap();
        parsed
            .severity
            .into_iter()
            .map(|entry| (entry.kind, entry.score))
            .collect::<Vec<_>>()
    };
    let with_word = stored(json!({ "severity": "MODERATE", "cwe_ids": ["CWE-1"] }));
    assert_eq!(with_word.len(), 2, "beside the vector: {with_word:?}");
    assert_eq!(
        with_word[1],
        (DATABASE_SPECIFIC.to_owned(), "MODERATE".to_owned())
    );
    for other in [
        json!(null),
        json!("HIGH"),
        json!([{ "severity": "HIGH" }]),
        json!({ "severity": 7 }),
        json!({ "severity": { "score": "HIGH" } }),
        json!({ "severity": " " }),
        json!({}),
    ] {
        assert_eq!(stored(other.clone()).len(), 1, "{other}");
    }
}

#[test]
fn a_record_keeps_its_keys_severity_and_affected_ranges_without_versions() {
    let parsed = parse("GHSA-hrxh-6v49-42gf.json", record().to_string().as_bytes()).unwrap();
    assert_eq!(
        parsed.keys,
        ["CVE-2025-0001", "CVE-2026-0042", "GHSA-hrxh-6v49-42gf"]
    );
    assert_eq!(
        parsed.modified.to_string(),
        "2026-12-10T08:15:30.123457Z",
        "to the microsecond"
    );
    assert_eq!(
        parsed.summary.as_deref(),
        Some("gRPC-Go HTTP/2 Rapid Reset vulnerability")
    );
    assert_eq!(parsed.severity[0].kind, "CVSS_V3");
    let affected = serde_json::to_value(&parsed.affected).unwrap();
    assert_eq!(
        affected,
        json!([{
            "package": { "ecosystem": "Go", "name": "google.golang.org/grpc", "purl": "pkg:golang/google.golang.org/grpc" },
            "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "1.56.3" }] }]
        }])
    );
    assert_eq!(parsed.withdrawn, None);
    let mut withdrawn = record();
    withdrawn["withdrawn"] = json!("2026-12-11T00:00:00Z");
    withdrawn["summary"] = json!("Rapid\u{0}Reset");
    let parsed = parse("x.json", withdrawn.to_string().as_bytes()).unwrap();
    assert_eq!(
        parsed.withdrawn.map(|at| at.to_string()).as_deref(),
        Some("2026-12-11T00:00:00Z")
    );
    assert_eq!(
        parsed.summary.as_deref(),
        Some("RapidReset"),
        "without U+0000"
    );
    let bare = json!({ "id": "PYSEC-2024-1", "modified": "2024-01-01T00:00:00Z", "summary": " " });
    let parsed = parse("PYSEC-2024-1.json", bare.to_string().as_bytes()).unwrap();
    assert_eq!(
        (parsed.keys.len(), parsed.summary, parsed.affected.len()),
        (1, None, 0)
    );
}

/// A change that makes the record invalid.
type Change = fn(&mut Value);

#[test]
fn a_record_that_fails_any_check_is_refused() {
    let refused: [(&str, Change); 7] = [
        ("id is empty", |doc| doc["id"] = json!(" ")),
        ("not a time", |doc| doc["modified"] = json!("10 Dec 2026")),
        ("withdrawn \"soon\" is not a time", |doc| {
            doc["withdrawn"] = json!("soon")
        }),
        ("not an OSV record", |doc| {
            doc["aliases"] = json!("CVE-2026-0042")
        }),
        ("not an OSV record", |doc| doc["upstream"] = json!([1])),
        ("not an OSV record", |doc| {
            doc["severity"][0].as_object_mut().unwrap().remove("score");
        }),
        ("not an OSV record", |doc| {
            doc["affected"][0]["package"]["name"] = json!(7)
        }),
    ];
    for (reason, change) in refused {
        let mut doc = record();
        change(&mut doc);
        let error = parse("x.json", doc.to_string().as_bytes())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(reason) && error.starts_with("the document is not valid: x.json"),
            "{reason}: {error}"
        );
    }
}

#[test]
fn a_well_formed_purl_is_a_query_without_qualifiers_and_alpine_is_asked_by_release() {
    let purl = |text: &str| Some(Query::Purl(text.to_owned()));
    let cases = [
        (
            "pkg:npm/%40scope/name@1.0.0?arch=x#sub",
            purl("pkg:npm/%40scope/name@1.0.0"),
        ),
        (
            "pkg:golang/google.golang.org/grpc@v1.58.2",
            purl("pkg:golang/google.golang.org/grpc@v1.58.2"),
        ),
        (
            "pkg:deb/debian/openssl@3.0.11-1~deb12u2?arch=amd64&distro=debian-12",
            purl("pkg:deb/debian/openssl@3.0.11-1~deb12u2"),
        ),
        (
            "pkg:apk/alpine/libstdc%2B%2B@13.2.1_git20231014-r0?arch=x86_64&distro=alpine-3.19.1",
            Some(Query::Package {
                ecosystem: "Alpine:v3.19".to_owned(),
                name: "libstdc++".to_owned(),
                version: "13.2.1_git20231014-r0".to_owned(),
            }),
        ),
        (
            "pkg:apk/alpine/musl@1.2.4-r2",
            purl("pkg:apk/alpine/musl@1.2.4-r2"),
        ),
        (
            "pkg:deb/ubuntu/openssl@3.0.2-0ubuntu1.10?arch=amd64&distro=ubuntu-22.04",
            purl("pkg:deb/ubuntu/openssl@3.0.2-0ubuntu1.10"),
        ),
        (
            "pkg:rpm/redhat/openssl@3.0.7-25.el9?arch=x86_64&distro=rhel-9.3",
            purl("pkg:rpm/redhat/openssl@3.0.7-25.el9"),
        ),
        (
            "pkg:apk/wolfi/glibc@2.39-r1?arch=x86_64&distro=wolfi-20230201",
            purl("pkg:apk/wolfi/glibc@2.39-r1"),
        ),
        ("pkg:generic/thing@1.0", purl("pkg:generic/thing@1.0")),
        ("pkg:npm/left-pad", None),
        ("pkg:npm/left-pad@", None),
        ("pkg:npm/%zzleft@1.0.0", None),
        ("pkg:npm/%4@1.0.0", None),
        ("pkg:npm/left%ff@1.0.0", None),
        ("pkg:/left-pad@1.0.0", None),
        ("pkg:npm/@1.0.0", None),
        ("pkg:npm/scope/@1.0.0", None),
        ("not a purl", None),
    ];
    for (stored, expected) in cases {
        assert_eq!(query(stored), expected, "{stored}");
    }
    let alpine = query("pkg:apk/alpine/musl@1.2.4-r2?distro=alpine-3.19.1").unwrap();
    assert_eq!(
        alpine.json(Some("t1")),
        json!({ "package": { "name": "musl", "ecosystem": "Alpine:v3.19" }, "version": "1.2.4-r2", "page_token": "t1" })
    );
}

#[test]
fn a_query_answer_has_one_result_per_query_with_valid_times() {
    let body = json!({ "results": [
        { "vulns": [{ "id": "GHSA-1", "modified": "2026-12-10T08:15:30Z" }], "next_page_token": "p2" },
        {}
    ]});
    let results = answer(body.to_string().as_bytes(), 2).unwrap();
    assert_eq!(results[0].0[0].id, "GHSA-1");
    assert_eq!(results[0].1.as_deref(), Some("p2"));
    assert!(results[1].0.is_empty() && results[1].1.is_none());
    assert!(
        answer(body.to_string().as_bytes(), 3)
            .unwrap_err()
            .to_string()
            .contains("2 results for 3")
    );
    let bad = json!({ "results": [{ "vulns": [{ "id": "GHSA-1", "modified": "yesterday" }] }] });
    assert!(
        answer(bad.to_string().as_bytes(), 1)
            .unwrap_err()
            .to_string()
            .contains("not a time")
    );
}

#[test]
fn the_full_mirror_reads_every_json_member() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in [
        ("GHSA-hrxh-6v49-42gf.json", record().to_string()),
        ("README", "x".to_owned()),
    ] {
        writer.start_file(name, options).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    let mut ids = Vec::new();
    records(Cursor::new(bytes), |record| {
        ids.push(record.id);
        Ok(())
    })
    .unwrap();
    assert_eq!(ids, ["GHSA-hrxh-6v49-42gf"]);
}
