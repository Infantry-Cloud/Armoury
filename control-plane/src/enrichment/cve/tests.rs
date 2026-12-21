//! The CVE List checks: the catch-up rule, the release URLs, a record's projection, each refusal and
//! the baseline's zip in a zip.

use std::io::{Cursor, Write};

use serde_json::{Value, json};

use super::*;

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn record(id: &str) -> Value {
    json!({
        "dataType": "CVE_RECORD",
        "dataVersion": "5.1",
        "cveMetadata": {
            "cveId": id, "state": "PUBLISHED", "assignerShortName": "apache",
            "assignerOrgId": "f0158376-9dc2-43b6-827c-5f631a4d8d09",
            "dateUpdated": "2025-02-04T14:25:34.416Z"
        },
        "containers": {
            "cna": {
                "descriptions": [
                    { "lang": "es", "value": "No." },
                    { "lang": "en-US", "value": "Apache Log4j2 JNDI features do not protect. More." }
                ],
                "metrics": [
                    { "cvssV3_1": { "version": "3.1", "baseScore": 10.0,
                        "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H" } },
                    { "other": { "type": "Textual" } },
                    { "cvssV2_0": { "version": "2.0", "baseScore": "9.3", "vectorString": "AV:N" } }
                ],
                "affected": [{ "vendor": "Apache", "product": "Log4j2", "versions": [] }]
            }
        }
    })
}

fn zip_of(members: &[(&str, Vec<u8>)], method: zip::CompressionMethod) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(method);
    for (name, bytes) in members {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn a_check_takes_a_baseline_then_each_delta_until_today() {
    let today = day("2026-12-12");
    assert_eq!(next(None, today), Step::Baseline);
    assert_eq!(
        next(Some(day("2026-12-10")), today),
        Step::Delta(day("2026-12-10"))
    );
    assert_eq!(
        next(Some(day("2026-11-12")), today),
        Step::Delta(day("2026-11-12")),
        "30 days"
    );
    assert_eq!(
        next(Some(day("2026-11-11")), today),
        Step::Baseline,
        "31 days"
    );
    assert_eq!(next(Some(today), today), Step::Current);
}

#[test]
fn the_release_urls_follow_the_cve_list_tags() {
    let base = Url::parse(crate::enrichment::CVE_LIST_URL).unwrap();
    let candidates = baseline_candidates(&base, day("2026-12-18")).unwrap();
    let releases = "https://github.com/CVEProject/cvelistV5/releases/download/";
    let at = |index: usize| {
        (
            candidates[index].0.to_string(),
            candidates[index].1.to_string(),
        )
    };
    assert_eq!(candidates.len(), 48);
    // On 2026-12-18 `cve_2026-12-18_0000Z` held the baseline of 12-17, and `_0100Z` held its own.
    for (index, tag, file) in [
        (0, "cve_2026-12-18_0000Z", "2026-12-18"),
        (1, "cve_2026-12-18_0100Z", "2026-12-18"),
        (23, "cve_2026-12-18_2300Z", "2026-12-18"),
        (24, "cve_2026-12-17_0000Z", "2026-12-17"),
        (47, "cve_2026-12-17_2300Z", "2026-12-17"),
    ] {
        let url = format!("{releases}{tag}/{file}_all_CVEs_at_midnight.zip.zip");
        assert_eq!(at(index), (file.to_owned(), url), "candidate {index}");
    }
    assert_eq!(
        delta_url(&base, day("2026-12-11")).unwrap().as_str(),
        "https://github.com/CVEProject/cvelistV5/releases/download/cve_2026-12-11_at_end_of_day/2026-12-11_delta_CVEs_at_end_of_day.zip"
    );
    assert_eq!(
        midnight(day("2026-12-11")).unwrap().to_string(),
        "2026-12-11T00:00:00Z"
    );
}

#[test]
fn a_published_record_keeps_its_cna_description_cvss_and_affected_data() {
    let bytes = record("CVE-2021-44228").to_string();
    let parsed = parse("cves/2021/44xxx/CVE-2021-44228.json", bytes.as_bytes()).unwrap();
    assert_eq!(parsed.cve_id, "CVE-2021-44228");
    assert_eq!(parsed.state, "PUBLISHED");
    assert_eq!(parsed.assigner.as_deref(), Some("apache"));
    assert_eq!(
        parsed.date_updated,
        Some("2025-02-04T14:25:34.416Z".parse().unwrap())
    );
    assert_eq!(
        parsed.description.as_deref(),
        Some("Apache Log4j2 JNDI features do not protect. More.")
    );
    // The v2 entry's score is a string, so it is not a score.
    assert_eq!(
        parsed.cvss,
        [Cvss {
            version: "3.1".to_owned(),
            vector: "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H".to_owned(),
            base_score: 10.0
        }]
    );
    assert_eq!(parsed.affected.unwrap()[0]["product"], "Log4j2");

    let mut local = record("CVE-2021-44228");
    local["containers"]["cna"]["descriptions"] =
        json!([{ "lang": "en_US", "value": "Underscored\u{0} English." }]);
    local["cveMetadata"]["dateUpdated"] = json!("2021-12-10T00:00:00");
    local["cveMetadata"]
        .as_object_mut()
        .unwrap()
        .remove("assignerShortName");
    let parsed = parse("CVE-2021-44228.json", local.to_string().as_bytes()).unwrap();
    assert_eq!(
        parsed.date_updated,
        Some("2021-12-10T00:00:00Z".parse().unwrap()),
        "no offset is UTC"
    );
    assert_eq!(
        parsed.assigner.as_deref(),
        Some("f0158376-9dc2-43b6-827c-5f631a4d8d09")
    );
    assert_eq!(
        parsed.description.as_deref(),
        Some("Underscored English."),
        "en_US, without U+0000"
    );

    let rejected = json!({ "dataType": "CVE_RECORD",
        "cveMetadata": { "cveId": "CVE-2026-0001", "state": "REJECTED" },
        "containers": { "cna": { "rejectedReasons": [] } } });
    let parsed = parse("CVE-2026-0001.json", rejected.to_string().as_bytes()).unwrap();
    assert_eq!(
        (parsed.state.as_str(), parsed.description, parsed.cvss.len()),
        ("REJECTED", None, 0)
    );
}

/// A change that makes the record invalid.
type Change = fn(&mut Value);

#[test]
fn a_record_that_fails_any_check_is_refused() {
    let refused: [(&str, Change); 6] = [
        ("not CVE_RECORD", |doc| {
            doc["dataType"] = json!("CVE_RECORD_V4")
        }),
        ("not a CVE ID", |doc| {
            doc["cveMetadata"]["cveId"] = json!("CVE-2021-123")
        }),
        ("it holds CVE-2021-44229", |doc| {
            doc["cveMetadata"]["cveId"] = json!("CVE-2021-44229")
        }),
        ("not PUBLISHED or REJECTED", |doc| {
            doc["cveMetadata"]["state"] = json!("RESERVED")
        }),
        ("without a CNA container", |doc| {
            doc["containers"].as_object_mut().unwrap().remove("cna");
        }),
        ("not a CVE record", |doc| {
            doc["cveMetadata"].as_object_mut().unwrap().remove("state");
        }),
    ];
    for (reason, change) in refused {
        let mut doc = record("CVE-2021-44228");
        change(&mut doc);
        let error = parse("cves/CVE-2021-44228.json", doc.to_string().as_bytes()).unwrap_err();
        let text = error.to_string();
        assert!(
            text.contains(reason) && text.contains("CVE-2021-44228.json"),
            "{reason}: {text}"
        );
    }
}

#[test]
fn a_baseline_is_a_zip_in_a_zip_and_only_its_cve_members_are_records() {
    let member = |id: &str| record(id).to_string().into_bytes();
    let inner = zip_of(
        &[
            (
                "cves/2021/44xxx/CVE-2021-44228.json",
                member("CVE-2021-44228"),
            ),
            ("cves/2026/0xxx/CVE-2026-0042.json", member("CVE-2026-0042")),
            ("cves/delta.json", b"{}".to_vec()),
            ("cves/deltaLog.json", b"[]".to_vec()),
        ],
        zip::CompressionMethod::Stored,
    );
    let outer = zip_of(&[("cves.zip", inner)], zip::CompressionMethod::Deflated);
    let folder = tempdir();
    let asset = folder.join("baseline.zip");
    std::fs::write(&asset, outer).unwrap();
    let unpacked = unpack_baseline(&asset, &folder).unwrap();
    let mut ids = Vec::new();
    let count = records(std::fs::File::open(&unpacked).unwrap(), |record| {
        ids.push(record.cve_id);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        (count, ids),
        (
            2,
            vec!["CVE-2021-44228".to_owned(), "CVE-2026-0042".to_owned()]
        )
    );
    std::fs::remove_dir_all(&folder).unwrap();

    let twice = zip_of(
        &[
            ("a/CVE-2026-0042.json", member("CVE-2026-0042")),
            ("b/CVE-2026-0042.json", member("CVE-2026-0042")),
        ],
        zip::CompressionMethod::Deflated,
    );
    let error = records(Cursor::new(twice), |_| Ok(())).unwrap_err();
    assert!(error.to_string().contains("listed twice"), "{error}");
    let mut truncated = zip_of(
        &[("deltaCves/CVE-2026-0042.json", member("CVE-2026-0042"))],
        zip::CompressionMethod::Deflated,
    );
    truncated.truncate(truncated.len() / 2);
    let error = records(Cursor::new(truncated), |_| Ok(())).unwrap_err();
    assert!(error.to_string().contains("not readable"), "{error}");
}

fn tempdir() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("armoury-cve-test-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir(&folder).unwrap();
    folder
}
