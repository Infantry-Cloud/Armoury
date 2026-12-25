//! The OpenVEX reader: each status and reason, times, products and every refusal.

use armoury_httpapi::models::{VendorStatus, VexFormat};
use serde_json::{Value, json};

use super::{read, refused, with};
use crate::triage::vex::schema;

fn document() -> Value {
    json!({
        "@context": "https://openvex.dev/ns/v0.2.0", "@id": "https://acme.example/vex/1",
        "author": " Acme Security ", "timestamp": "2026-11-12T09:00:00Z", "version": 3,
        "statements": [{
            "vulnerability": { "name": "GHSA-jfh8-c2jp-5v3q",
                "aliases": ["CVE-2021-44228", "GHSA-jfh8-c2jp-5v3q"] },
            "products": [{ "@id": "pkg:maven/com.acme/app@1.0" }],
            "status": "not_affected", "justification": "vulnerable_code_not_present"
        }]
    })
}

fn accepted(document: &Value) -> super::Document {
    schema::openvex(document).unwrap();
    read(document)
}

fn saying(fields: &Value) -> Value {
    let mut statement = json!({ "vulnerability": { "name": "CVE-1" } });
    for (key, value) in fields.as_object().unwrap() {
        statement[key] = value.clone();
    }
    with(&document(), "/statements/0", Some(statement))
}

#[test]
fn a_document_has_its_author_id_version_and_statements() {
    let read = accepted(&document());
    assert_eq!(read.format, VexFormat::Openvex);
    assert_eq!(read.vendor, "Acme Security");
    let id = read.document_id.as_deref();
    assert_eq!(id, Some("https://acme.example/vex/1"));
    assert_eq!(read.version, 3);
    assert_eq!(read.issued_at, "2026-11-12T09:00:00Z".parse().ok());
    let [said] = &read.statements[..] else {
        panic!("{read:?}")
    };
    assert_eq!(said.ids, ["GHSA-jfh8-c2jp-5v3q", "CVE-2021-44228"]);
    assert_eq!(said.stated_at, None);
    let spaced = with(
        &document(),
        "/statements/0/vulnerability/name",
        Some(json!(" CVE-1 ")),
    );
    assert_eq!(accepted(&spaced).statements[0].ids[0], "CVE-1");

    // The last update is the time of the document and of a statement.
    let updated = with(
        &document(),
        "/last_updated",
        Some(json!("2026-11-13T10:00:00.5+01:00")),
    );
    let updated = with(
        &updated,
        "/statements/0/timestamp",
        Some(json!("2026-01-01T00:00:00Z")),
    );
    let read = accepted(&updated);
    assert_eq!(read.issued_at, "2026-11-13T09:00:00.5Z".parse().ok());
    assert_eq!(
        read.statements[0].stated_at,
        "2026-01-01T00:00:00Z".parse().ok()
    );
    let updated = with(
        &updated,
        "/statements/0/last_updated",
        Some(json!("2026-02-01T00:00:00Z")),
    );
    assert_eq!(
        accepted(&updated).statements[0].stated_at,
        "2026-02-01T00:00:00Z".parse().ok()
    );
}

#[test]
fn each_status_keeps_its_reason_and_the_vendors_text() {
    use VendorStatus::{Affected, Fixed, NotAffected, UnderInvestigation};
    let codes = [
        "component_not_present",
        "vulnerable_code_not_present",
        "vulnerable_code_not_in_execute_path",
        "vulnerable_code_cannot_be_controlled_by_adversary",
        "inline_mitigations_already_exist",
    ];
    let mut cases = vec![
        (
            json!({ "status": "not_affected", "impact_statement": " Not <b>used</b>.\n" }),
            NotAffected,
            None,
            Some(" Not <b>used</b>.\n"),
        ),
        (
            json!({ "status": "affected", "action_statement": "Update.", "status_notes": "n" }),
            Affected,
            None,
            Some("Update."),
        ),
        (
            json!({ "status": "fixed", "status_notes": "In 1.1." }),
            Fixed,
            None,
            Some("In 1.1."),
        ),
        (json!({ "status": "fixed" }), Fixed, None, None),
        (
            json!({ "status": "under_investigation" }),
            UnderInvestigation,
            None,
            None,
        ),
    ];
    for code in codes {
        cases.push((
            json!({ "status": "not_affected", "justification": code, "status_notes": "n" }),
            NotAffected,
            Some(code),
            Some("n"),
        ));
    }
    for (fields, status, justification, text) in cases {
        let read = accepted(&saying(&fields));
        let said = &read.statements[0];
        assert_eq!(said.status, status, "{fields}");
        assert_eq!(said.stated_status, status.to_string());
        assert_eq!(said.justification.as_deref(), justification, "{fields}");
        assert_eq!(said.text.as_deref(), text, "{fields}");
        assert!(said.products.is_empty(), "a statement can name no product");
    }
}

#[test]
fn a_product_has_a_name_exact_identifiers_and_its_parts() {
    let hex = "9f".repeat(32);
    let upper = hex.to_uppercase();
    let products = json!([
        { "@id": format!("pkg:oci/app@sha256:{hex}?repository_url=ghcr.io/acme/app"),
          "subcomponents": [
            { "@id": "pkg:npm/lib@1.0.0" },
            { "identifiers": { "cpe23": "cpe:2.3:a:acme:lib:1.0.0:*:*:*:*:*:*:*" } }] },
        { "@id": format!("https://ghcr.io/acme/app@sha256:{upper}") },
        { "@id": "https://acme.example/app", "hashes": { "sha-256": upper } },
        { "@id": "https://acme.example/app", "identifiers": { "purl": "pkg:npm/app@1" },
          "hashes": { "md5": "00" } },
        { "identifiers": { "cpe22": "cpe:/a:acme:app:1" } },
    ]);
    let read = accepted(&with(&document(), "/statements/0/products", Some(products)));
    let products = &read.statements[0].products;
    assert_eq!(products.len(), 6, "{products:?}");
    for product in &products[..4] {
        assert_eq!(
            product.identity.digests,
            std::slice::from_ref(&hex),
            "{product:?}"
        );
        assert!(product.identity.hashed);
    }
    let parts: Vec<_> = products
        .iter()
        .map(|product| product.part.as_ref().map(|(name, _)| name.as_str()))
        .collect();
    assert_eq!(parts[0], Some("pkg:npm/lib@1.0.0"));
    assert_eq!(
        parts[1],
        Some("cpe:2.3:a:acme:lib:1.0.0:*:*:*:*:*:*:*"),
        "a CPE is a name only"
    );
    let (_, cpe) = products[1].part.as_ref().unwrap();
    assert_eq!(cpe, &super::super::Identity::default());
    assert_eq!(parts[2..], [None; 4]);
    let hashed = &products[4].identity;
    assert_eq!((hashed.digests.len(), hashed.purls.len()), (0, 1));
    assert!(hashed.hashed, "a hash of another kind counts");
    assert_eq!(products[5].name, "cpe:/a:acme:app:1");
}

#[test]
fn an_invalid_document_is_refused_with_the_place_and_the_reason() {
    let long = "a".repeat(501);
    let id = |length: usize| json!("C".repeat(length));
    let nul = json!("a\u{0}b");
    #[rustfmt::skip]
    let cases = [
        ("/author", None, "names no author"),
        ("/author", Some(json!(" ")), "names no author"),
        ("/author", Some(json!(long)), "more than 500 characters"),
        ("/author", Some(json!(7)), "author: invalid type"),
        ("/author", Some(Value::Null), "author: invalid type"),
        ("/author", Some(nul.clone()), "author: it has a character that cannot be stored"),
        ("/@id", None, "missing field `@id`"),
        ("/@id", Some(json!("")), "@id: it is empty"),
        ("/@id", Some(json!(long)), "@id: it has more than 500 characters"),
        ("/timestamp", None, "missing field `timestamp`"),
        ("/timestamp", Some(json!("yesterday")), "timestamp: it is not a time"),
        ("/timestamp", Some(json!("2026-11-12")), "timestamp: it is not a time"),
        ("/timestamp", Some(json!("-000001-11-12T00:00:00Z")), "timestamp: it is not a time"),
        ("/version", None, "missing field `version`"),
        ("/version", Some(json!(0)), "version: it must be 1 or higher"),
        ("/version", Some(json!("1")), "version: invalid type"),
        ("/statements", None, "missing field `statements`"),
        ("/statements", Some(json!([])), "has no statement"),
        ("/statements/0", Some(json!(["CVE-1"])), "statements[0]: invalid type"),
        ("/statements/0/vulnerability", None, "statements[0]: missing field `vulnerability`"),
        ("/statements/0/vulnerability", Some(json!("CVE-1")), "statements[0].vulnerability: invalid type"),
        ("/statements/0/vulnerability/name", None, "missing field `name`"),
        ("/statements/0/vulnerability/name", Some(json!("  ")), "vulnerability.name: it is empty"),
        ("/statements/0/vulnerability/name", Some(id(201)), "vulnerability.name: it has more than 200"),
        ("/statements/0/vulnerability/aliases/1", Some(id(201)), "vulnerability.aliases[1]: it has more than 200"),
        ("/statements/0/vulnerability/aliases/0", Some(nul.clone()), "aliases[0]: it has a character"),
        ("/statements/0/status", None, "statements[0]: missing field `status`"),
        ("/statements/0/status", Some(json!("safe")), "statements[0].status: unknown variant `safe`"),
        ("/statements/0/status", Some(json!("affected")), "statements[0]: `affected` needs an action_statement"),
        ("/statements/0/justification", None, "statements[0]: `not_affected` needs a justification or an impact"),
        ("/statements/0/justification", Some(json!("")), "needs a justification or an impact"),
        ("/statements/0/justification", Some(json!("code_not_present")), "statements[0].justification: `code_not_present` is not"),
        ("/statements/0/impact_statement", Some(nul), "impact_statement: it has a character"),
        ("/statements/0/products/0", Some(json!("pkg:npm/lib@1")), "statements[0].products[0]: invalid type"),
        ("/statements/0/products/0/@id", None, "statements[0].products[0]: a product needs an @id"),
        ("/statements/0/products/0/@id", Some(id(2001)), "products[0].@id: it has more than 2000"),
        ("/statements/0/products/0/subcomponents", Some(json!([{}])), "products[0].subcomponents[0]: a product needs"),
    ];
    for (pointer, to, expected) in cases {
        let reason = refused(&with(&document(), pointer, to.clone()));
        assert!(
            reason.contains(expected),
            "{pointer} {to:?}: {reason:?}, not {expected:?}"
        );
    }
    // The longest vulnerability ID is taken.
    let longest = with(
        &document(),
        "/statements/0/vulnerability/name",
        Some(id(200)),
    );
    assert_eq!(accepted(&longest).statements.len(), 1);
}
