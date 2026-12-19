//! The end-of-life document checks and the exact-identifier match.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::*;

fn document() -> Value {
    json!({
        "schema_version": "1.2.1",
        "generated_at": "2026-12-19T00:07:21+00:00",
        "total": 3,
        "result": [
            {
                "name": "django",
                "identifiers": [
                    { "type": "purl", "id": "pkg:pypi/django" },
                    { "type": "purl", "id": "pkg:github/django/django" },
                    { "type": "cpe", "id": "cpe:2.3:a:djangoproject:django" }
                ],
                "releases": [
                    { "name": "5.2", "isEol": false, "eolFrom": "2028-04-30", "latest": {} },
                    { "name": "3.2", "isEol": true, "eolFrom": "2024-04-01" }
                ]
            },
            {
                "name": "python",
                "identifiers": [
                    { "type": "purl", "id": "pkg:deb/debian/python3.11" },
                    { "type": "purl", "id": "pkg:apk/alpine/python3?repository_url=x" }
                ],
                "releases": [{ "name": "3.11", "isEol": false, "eolFrom": null }]
            },
            { "name": "windows", "identifiers": [], "releases": [{ "name": "11", "isEol": false, "eolFrom": null }] }
        ]
    })
}

type Change = fn(&mut Value);

fn parsed(document: &Value) -> Result<Dataset, Error> {
    parse(document.to_string().as_bytes())
}

fn date(text: &str) -> Date {
    text.parse().unwrap()
}

#[test]
fn a_valid_document_keeps_the_cycles_of_each_covered_purl() {
    let dataset = parsed(&document()).unwrap();
    assert_eq!(dataset.version, "2026-12-19T00:07:21Z");
    assert_eq!(dataset.published, "2026-12-19T00:07:21Z".parse().unwrap());
    let rows: Vec<(&str, &str, Option<Date>, bool)> = dataset
        .rows
        .iter()
        .map(|row| {
            (
                row.purl.as_str(),
                row.cycle.as_str(),
                row.eol_from,
                row.is_eol,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("pkg:apk/alpine/python3", "3.11", None, false),
            ("pkg:deb/debian/python3.11", "3.11", None, false),
            ("pkg:pypi/django", "3.2", Some(date("2024-04-01")), true),
            ("pkg:pypi/django", "5.2", Some(date("2028-04-30")), false),
        ]
    );
}

#[test]
fn a_document_that_fails_any_check_is_refused_whole() {
    let refused: [(&str, Change); 10] = [
        ("schema_version", |doc| {
            doc["schema_version"] = json!("2.0.0")
        }),
        ("generated_at", |doc| {
            doc["generated_at"] = json!("19 Dec 2026")
        }),
        ("total", |doc| doc["total"] = json!(4)),
        ("total", |doc| {
            doc["total"] = json!(0);
            doc["result"] = json!([]);
        }),
        ("not a date", |doc| {
            doc["result"][0]["releases"][0]["eolFrom"] = json!("2028-02-30");
        }),
        ("not a date", |doc| {
            doc["result"][0]["releases"][0]["eolFrom"] = json!("2028-04-30T00:00:00Z");
        }),
        ("listed twice", |doc| {
            doc["result"][0]["releases"][1]["name"] = json!("5.2");
        }),
        ("listed twice", |doc| {
            doc["result"][1]["name"] = json!("django")
        }),
        ("pkg:<type>/<name>", |doc| {
            doc["result"][0]["identifiers"][0]["id"] = json!("pkg:pypi/");
        }),
        ("not an endoflife.date products document", |doc| {
            doc["result"][0]["releases"][0]
                .as_object_mut()
                .unwrap()
                .remove("isEol");
        }),
    ];
    for (reason, change) in refused {
        let mut doc = document();
        change(&mut doc);
        let refusal = parsed(&doc);
        assert!(
            matches!(&refusal, Err(Error::Invalid(said)) if said.contains(reason)),
            "{reason}: {refusal:?}"
        );
    }
    let mut uncovered = document();
    uncovered["result"][0]["identifiers"] = json!([]);
    uncovered["result"][1]["identifiers"] =
        json!([{ "type": "purl", "id": "pkg:docker/library/python" }]);
    assert!(matches!(parsed(&uncovered), Err(Error::Invalid(said)) if said.contains("no product")));
    let mut large = vec![b' '; usize::try_from(LIMIT).unwrap() + 1];
    large[0] = b'{';
    assert!(matches!(parse(&large), Err(Error::Invalid(said)) if said.contains("larger than")));
}

fn cycle(product: &str, name: &str, eol_from: Option<&str>, is_eol: bool) -> Cycle {
    Cycle {
        product: product.to_owned(),
        cycle: name.to_owned(),
        eol_from: eol_from.map(date),
        is_eol,
    }
}

#[test]
fn a_package_matches_only_its_exact_purl_and_longest_cycle() {
    let cycles = HashMap::from([
        (
            "pkg:pypi/django".to_owned(),
            vec![
                cycle("django", "3", None, true),
                cycle("django", "3.2", Some("2024-04-01"), true),
                cycle("django", "3.12", Some("2031-10-31"), false),
                cycle("django", "5.2", None, false),
            ],
        ),
        (
            "pkg:deb/debian/python3.11".to_owned(),
            vec![cycle("python", "3.11", Some("2027-10-31"), false)],
        ),
        (
            "pkg:npm/@angular/core".to_owned(),
            vec![cycle("angular", "17", Some("2025-05-15"), true)],
        ),
    ]);
    let today = date("2026-12-19");
    let judged = |purl: Option<&str>, version: &str| {
        let (status, found) = judge(purl, version, &cycles, today);
        (status, found.map(|found| found.cycle.as_str()))
    };
    // Past from its date on, by version prefix, whatever the qualifiers.
    assert_eq!(
        judged(Some("pkg:pypi/django@3.2.25"), "3.2.25"),
        (Status::Past, Some("3.2"))
    );
    assert_eq!(
        judged(Some("pkg:pypi/django@3.2.25?x=1#sub"), "3.2.25"),
        (Status::Past, Some("3.2"))
    );
    assert_eq!(
        judged(
            Some("pkg:deb/debian/python3.11@3.11.2-6?arch=amd64"),
            "3.11.2-6"
        ),
        (Status::Supported, Some("3.11"))
    );
    assert_eq!(
        judged(Some("pkg:PyPI/django@3.12.1"), "v3.12.1"),
        (Status::Supported, Some("3.12"))
    );
    assert_eq!(
        judged(Some("pkg:pypi/django@1:5.2"), "1:5.2"),
        (Status::Supported, Some("5.2"))
    );
    assert_eq!(
        judged(Some("pkg:npm/%40angular/core@17.3.0"), "17.3.0"),
        (Status::Past, Some("17"))
    );
    // `isEol` without a date is past; a version that only shares digits is not that cycle.
    assert_eq!(
        judged(Some("pkg:pypi/django@3.1"), "3.1"),
        (Status::Past, Some("3"))
    );
    assert_eq!(
        judged(Some("pkg:pypi/django@9.0"), "9.0"),
        (Status::Unknown, None)
    );
    assert_eq!(
        judged(Some("pkg:pypi/django@5.20"), "5.20"),
        (Status::Unknown, None)
    );
    // No purl, another name or type, or a near name: never supported.
    for purl in [
        None,
        Some("pkg:pypi/djangoo@3.2"),
        Some("pkg:npm/django@3.2"),
        Some("django"),
    ] {
        assert_eq!(judged(purl, "3.2.25"), (Status::Unknown, None), "{purl:?}");
    }
    // The day of `eolFrom` is past; the day before is supported.
    let on = |day| judge(Some("pkg:pypi/django@3.2"), "3.2", &cycles, date(day)).0;
    assert_eq!(on("2024-04-01"), Status::Past);
    assert_eq!(on("2024-03-31"), Status::Supported);
}

#[test]
fn two_products_under_one_purl_take_the_longer_cycle_then_the_first_name() {
    let cycles = HashMap::from([(
        "pkg:generic/varnish".to_owned(),
        vec![
            cycle("varnish-b", "7.1", Some("2020-01-01"), true),
            cycle("varnish-a", "7.1", None, false),
            cycle("varnish-c", "7", None, false),
        ],
    )]);
    let (status, found) = judge(
        Some("pkg:generic/varnish@7.1.2"),
        "7.1.2",
        &cycles,
        date("2026-12-19"),
    );
    assert_eq!(status, Status::Supported);
    assert_eq!(found.map(|found| found.product.as_str()), Some("varnish-a"));
}

#[test]
fn a_purl_key_drops_version_qualifiers_and_subpath() {
    assert_eq!(
        purl_key("pkg:npm/%40scope/name@1.0.0").as_deref(),
        Some("pkg:npm/@scope/name")
    );
    assert_eq!(
        purl_key("pkg:npm/@scope/name").as_deref(),
        Some("pkg:npm/@scope/name")
    );
    assert_eq!(
        purl_key("pkg:npm/a%2Bf/b%+f").as_deref(),
        Some("pkg:npm/a+f/b%+f")
    );
    assert_eq!(
        purl_key("pkg:MAVEN/org.apache/commons@1?type=jar#x").as_deref(),
        Some("pkg:maven/org.apache/commons")
    );
    for refused in ["npm/x", "pkg:", "pkg:npm", "pkg:npm/", "pkg:npm/@1.0"] {
        assert_eq!(purl_key(refused), None, "{refused}");
    }
}
