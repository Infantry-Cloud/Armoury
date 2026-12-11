//! The KEV catalogue checks: a valid catalogue and each refusal.

use serde_json::{Value, json};

use super::*;

fn catalogue() -> Value {
    json!({
        "title": "CISA Catalog of Known Exploited Vulnerabilities",
        "catalogVersion": "2026.12.10",
        "dateReleased": "2026-12-10T20:48:33.5411Z",
        "count": 2,
        "vulnerabilities": [
            { "cveID": "CVE-2021-44228", "vendorProject": "Apache", "dateAdded": "2021-12-10" },
            { "cveID": "CVE-2026-136858", "dateAdded": "2026-12-09" }
        ]
    })
}

/// A change that makes the catalogue invalid.
type Change = fn(&mut Value);

fn parsed(document: &Value) -> Result<Catalogue, Error> {
    parse(document.to_string().as_bytes())
}

#[test]
fn a_valid_catalogue_keeps_its_version_release_and_entries() {
    let catalogue = parsed(&catalogue()).unwrap();
    assert_eq!(catalogue.version, "2026.12.10");
    assert_eq!(
        catalogue.published,
        "2026-12-10T20:48:33.5411Z".parse::<Timestamp>().unwrap()
    );
    assert_eq!(
        catalogue.entries,
        [
            Entry {
                cve_id: "CVE-2021-44228".to_owned(),
                added: "2021-12-10".parse().unwrap()
            },
            Entry {
                cve_id: "CVE-2026-136858".to_owned(),
                added: "2026-12-09".parse().unwrap()
            }
        ]
    );
}

#[test]
fn a_catalogue_that_fails_any_check_is_refused_whole() {
    let refused: [(&str, Change); 11] = [
        ("count", |doc| doc["count"] = json!(3)),
        ("count", |doc| {
            doc["count"] = json!(0);
            doc["vulnerabilities"] = json!([]);
        }),
        ("CVE ID", |doc| {
            doc["vulnerabilities"][1]["cveID"] = json!("GHSA-hrxh-6v49-42gf");
        }),
        ("twice", |doc| {
            doc["vulnerabilities"][1]["cveID"] = json!("CVE-2021-44228");
        }),
        ("not a date", |doc| {
            doc["vulnerabilities"][0]["dateAdded"] = json!("10 Dec 2021");
        }),
        ("not a date", |doc| {
            doc["vulnerabilities"][0]["dateAdded"] = json!("2021-02-30");
        }),
        ("catalogVersion", |doc| doc["catalogVersion"] = json!(" ")),
        ("dateReleased", |doc| {
            doc["dateReleased"] = json!("2026-12-10")
        }),
        ("not a KEV catalogue", |doc| {
            doc.as_object_mut().unwrap().remove("count");
        }),
        ("not a KEV catalogue", |doc| {
            doc["vulnerabilities"][0]
                .as_object_mut()
                .unwrap()
                .remove("dateAdded");
        }),
        ("not a KEV catalogue", |doc| *doc = json!([])),
    ];
    for (reason, change) in refused {
        let mut document = catalogue();
        change(&mut document);
        match parsed(&document) {
            Err(Error::Invalid(message)) => assert!(message.contains(reason), "{message}"),
            other => panic!("{document}: {other:?}"),
        }
    }
    assert!(matches!(
        parse(b"{\"catalogVersion\""),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn a_long_id_date_or_release_is_quoted_cut() {
    let long = "x".repeat(10_000);
    let changes: [fn(&mut Value, &str); 4] = [
        |doc, long| doc["vulnerabilities"][1]["cveID"] = json!(long),
        |doc, long| doc["vulnerabilities"][0]["dateAdded"] = json!(long),
        |doc, long| doc["dateReleased"] = json!(long),
        |doc, long| doc["count"] = json!(long),
    ];
    for change in changes {
        let mut document = catalogue();
        change(&mut document, &long);
        let Err(Error::Invalid(message)) = parsed(&document) else {
            panic!("refused: {document}");
        };
        assert!(message.contains(&long[..90]), "{message}");
        assert!(
            message.contains('…') && !message.contains(&long[..121]),
            "{message}"
        );
        assert!(message.len() < 250, "{message}");
    }
}
