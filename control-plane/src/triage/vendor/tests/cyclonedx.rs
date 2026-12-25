//! The CycloneDX reader: each state and justification, who the vendor is, what a component is a part of,
//! version statuses and every refusal.

use armoury_httpapi::models::{VendorStatus, VexFormat};
use serde_json::{Value, json};

use super::{read, refused, with};
use crate::triage::vex::schema;

fn document() -> Value {
    json!({
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 2,
        "serialNumber": "urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79",
        "metadata": { "timestamp": "2026-11-12T09:00:00Z", "supplier": { "name": "Acme" } },
        "components": [{ "type": "library", "bom-ref": "lib", "name": "lib", "version": "1.0.0",
            "purl": "pkg:npm/lib@1.0.0" }],
        "vulnerabilities": [{ "id": "GHSA-1",
            "references": [{ "id": "CVE-1", "source": { "name": "NVD" } }],
            "analysis": { "state": "not_affected", "justification": "code_not_reachable",
                "detail": "Not called.", "lastUpdated": "2026-11-11T00:00:00Z" },
            "affects": [{ "ref": "lib" }] }]
    })
}

fn accepted(document: &Value) -> super::Document {
    schema::cyclonedx_schema(document).unwrap();
    read(document)
}

/// Each product as its name, its component and the purls of the innermost one.
fn products(document: &Value) -> Vec<(String, Option<String>, Vec<String>)> {
    accepted(document)
        .statements
        .into_iter()
        .flat_map(|said| said.products)
        .map(|product| {
            let (part, identity) = match product.part {
                Some((name, identity)) => (Some(name), identity),
                None => (None, product.identity),
            };
            let purls = identity.purls.iter().map(ToString::to_string).collect();
            (product.name, part, purls)
        })
        .collect()
}

fn is(name: &str, part: Option<&str>, purls: &[&str]) -> (String, Option<String>, Vec<String>) {
    let purls = purls.iter().map(|&purl| purl.to_owned()).collect();
    (name.to_owned(), part.map(str::to_owned), purls)
}

#[test]
fn a_document_has_its_supplier_serial_number_version_and_statements() {
    for version in ["1.4", "1.5", "1.6"] {
        let read = read(&with(&document(), "/specVersion", Some(json!(version))));
        assert_eq!(read.format, VexFormat::Cyclonedx);
        assert_eq!((read.vendor.as_str(), read.version), ("Acme", 2));
        assert_eq!(read.issued_at, "2026-11-12T09:00:00Z".parse().ok());
        let [said] = &read.statements[..] else {
            panic!("{read:?}")
        };
        assert_eq!(said.ids, ["GHSA-1", "CVE-1"]);
        assert_eq!(said.text.as_deref(), Some("Not called."));
        assert_eq!(said.stated_at, "2026-11-11T00:00:00Z".parse().ok());
    }
    // Without a serial number, version and times, which the format allows.
    let mut bare = document();
    for pointer in [
        "/serialNumber",
        "/version",
        "/metadata/timestamp",
        "/vulnerabilities/0/analysis/lastUpdated",
    ] {
        bare = with(&bare, pointer, None);
    }
    let read = accepted(&bare);
    assert_eq!((read.document_id, read.version), (None, 1));
    assert_eq!((read.issued_at, read.statements[0].stated_at), (None, None));
}

#[test]
fn the_vendor_is_the_first_party_that_has_a_name() {
    let named = |name: &str| json!({ "name": name });
    let mut metadata = json!({ "supplier": named("supplier"), "manufacturer": named("manufacturer"),
        "manufacture": named("manufacture"), "authors": [{}, named("author"), named("other")] });
    for vendor in ["supplier", "manufacturer", "manufacture", "author"] {
        let document = with(&document(), "/metadata", Some(metadata.clone()));
        assert_eq!(accepted(&document).vendor, vendor);
        metadata[vendor] = named(" ");
    }
    for nobody in [
        json!({}),
        json!({ "supplier": {} }),
        json!({ "authors": [{}] }),
    ] {
        let reason = refused(&with(&document(), "/metadata", Some(nobody)));
        assert!(reason.contains("names no author"), "{reason}");
    }
    let reason = refused(&with(&document(), "/metadata", None));
    assert!(reason.contains("names no author"), "{reason}");
}

#[test]
fn each_state_and_justification_is_read_and_the_vendors_word_kept() {
    use VendorStatus::{Affected, Fixed, NotAffected, UnderInvestigation};
    for (state, status) in [
        ("not_affected", NotAffected),
        ("false_positive", NotAffected),
        ("exploitable", Affected),
        ("resolved", Fixed),
        ("resolved_with_pedigree", Fixed),
        ("in_triage", UnderInvestigation),
    ] {
        // CycloneDX needs no reason for any state.
        let analysis = json!({ "state": state });
        let document = with(&document(), "/vulnerabilities/0/analysis", Some(analysis));
        let said = &accepted(&document).statements[0];
        assert_eq!((said.status, said.stated_status.as_str()), (status, state));
        assert_eq!((&said.justification, &said.text), (&None, &None));
    }
    for code in [
        "code_not_present",
        "code_not_reachable",
        "requires_configuration",
        "requires_dependency",
        "requires_environment",
        "protected_by_compiler",
        "protected_at_runtime",
        "protected_at_perimeter",
        "protected_by_mitigating_control",
    ] {
        let at = "/vulnerabilities/0/analysis/justification";
        let said = &accepted(&with(&document(), at, Some(json!(code)))).statements[0];
        assert_eq!(said.justification.as_deref(), Some(code));
    }
}

#[test]
fn a_component_is_a_part_of_the_one_that_holds_it() {
    assert_eq!(
        products(&document()),
        [is("lib 1.0.0", None, &["pkg:npm/lib@1.0.0"])]
    );
    let app = json!({ "type": "application", "bom-ref": "app", "group": "com.acme",
        "name": "app", "version": "2", "purl": "pkg:maven/com.acme/app@2" });
    let inside = with(&document(), "/metadata/component", Some(app.clone()));
    let lib = is("com.acme/app 2", Some("lib 1.0.0"), &["pkg:npm/lib@1.0.0"]);
    assert_eq!(products(&inside), std::slice::from_ref(&lib));

    // Nested in another component, with and without a product of the document.
    let mut holder = app.clone();
    holder["components"] = document()["components"].clone();
    let nested = with(&document(), "/components", Some(json!([holder.clone()])));
    assert_eq!(products(&nested), std::slice::from_ref(&lib));
    let bundle = json!({ "type": "application", "name": "bundle", "version": "9" });
    let nested = with(&nested, "/metadata/component", Some(bundle));
    assert_eq!(products(&nested), std::slice::from_ref(&lib));
    let mut own = with(&document(), "/components", Some(json!([])));
    own["metadata"]["component"] = holder;
    assert_eq!(products(&own), [lib]);

    // Two levels deep, the product is the outermost component that Armoury can identify.
    let mut image = json!({ "type": "container", "name": "image", "version": format!("sha256:{}", "9f".repeat(32)),
        "purl": "pkg:oci/image" });
    image["components"] = json!([nested["components"][0]]);
    let mut deep = with(&document(), "/components", Some(json!([])));
    deep["metadata"]["component"] =
        json!({ "type": "application", "name": "bundle", "components": [image] });
    let read = accepted(&deep);
    let product = &read.statements[0].products[0];
    assert!(product.name.starts_with("image sha256:"), "{product:?}");
    assert_eq!(
        product.identity.digests,
        ["9f".repeat(32)],
        "from its version"
    );
    assert_eq!(
        product.part.as_ref().map(|(name, _)| name.as_str()),
        Some("lib 1.0.0")
    );

    // The product itself, and references that name no component of the document.
    let link = "urn:cdx:3e671687-395b-41f5-a30f-a58921a69b79/1#lib";
    let affects = json!([{ "ref": "app" }, { "ref": link }, { "ref": "pkg:npm/lib@1.0.0" }]);
    let own = with(&inside, "/vulnerabilities/0/affects", Some(affects));
    assert_eq!(
        products(&own),
        [
            is("com.acme/app 2", None, &["pkg:maven/com.acme/app@2"]),
            is(link, None, &[]),
            is("pkg:npm/lib@1.0.0", None, &[]),
        ]
    );
}

#[test]
fn the_versions_of_a_component_have_their_own_status() {
    let versions = json!([{ "ref": "lib", "versions": [
        { "version": "1.0.0" },
        { "version": "1.1.0", "status": "affected" },
        { "version": "2.0.0", "status": "unaffected" },
        { "range": "vers:npm/>=3.0.0", "status": "unaffected" },
        { "version": "4.0.0", "status": "unknown" }] }]);
    let mut exploitable = with(&document(), "/vulnerabilities/0/affects", Some(versions));
    exploitable["vulnerabilities"][0]["analysis"] =
        json!({ "state": "exploitable", "detail": "Update." });
    let read = accepted(&exploitable);
    let said: Vec<_> = read
        .statements
        .iter()
        .map(|said| {
            let names: Vec<_> = said.products.iter().map(|one| one.name.as_str()).collect();
            let text = said.text.as_deref();
            (said.status, said.stated_status.as_str(), text, names)
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                VendorStatus::Affected,
                "exploitable",
                Some("Update."),
                vec!["lib 1.0.0", "lib 1.1.0"]
            ),
            (
                VendorStatus::NotAffected,
                "unaffected",
                None,
                vec!["lib 2.0.0", "lib vers:npm/>=3.0.0"]
            ),
            (
                VendorStatus::UnderInvestigation,
                "unknown",
                None,
                vec!["lib 4.0.0"]
            ),
        ]
    );
    let purls: Vec<_> = products(&exploitable)
        .into_iter()
        .map(|(_, _, purls)| purls.join(" "))
        .collect();
    assert_eq!(
        purls,
        [
            "pkg:npm/lib@1.0.0",
            "pkg:npm/lib@1.1.0",
            "pkg:npm/lib@2.0.0",
            "",
            "pkg:npm/lib@4.0.0"
        ]
    );
}

#[test]
fn a_component_with_a_version_never_stands_for_every_version() {
    let bare = with(
        &document(),
        "/components/0/purl",
        Some(json!("pkg:npm/lib")),
    );
    assert_eq!(
        products(&bare),
        [is("lib 1.0.0", None, &["pkg:npm/lib@1.0.0"])]
    );
    let every = with(&bare, "/components/0/version", None);
    assert_eq!(products(&every), [is("lib", None, &["pkg:npm/lib"])]);
    // A hash is of one version, so it does not go to another one.
    let hash = json!([{ "alg": "SHA-256", "content": "9f".repeat(32) }]);
    let hashed = with(&document(), "/components/0/hashes", Some(hash));
    let affects =
        json!([{ "ref": "lib", "versions": [{ "version": "1.0.0" }, { "version": "2" }] }]);
    let read = accepted(&with(&hashed, "/vulnerabilities/0/affects", Some(affects)));
    let digests: Vec<_> = read.statements[0]
        .products
        .iter()
        .map(|product| (product.identity.digests.len(), product.identity.hashed))
        .collect();
    assert_eq!(digests, [(1, true), (0, false)]);
}

#[test]
fn only_an_analysed_vulnerability_is_a_statement() {
    let mut two = document();
    let known = json!({ "id": "CVE-2", "affects": [{ "ref": "lib" }] });
    two["vulnerabilities"].as_array_mut().unwrap().push(known);
    let detail = json!({ "id": "CVE-3", "analysis": { "detail": "Later." } });
    two["vulnerabilities"].as_array_mut().unwrap().push(detail);
    assert_eq!(accepted(&two).statements.len(), 1);
    let none = with(&two, "/vulnerabilities/0", None);
    assert_eq!(refused(&none), "The document has no statement.");
    let none = with(&document(), "/vulnerabilities", None);
    assert_eq!(refused(&none), "The document has no statement.");
    // An analysis that names no product is stored and matches nothing.
    let nothing = with(&document(), "/vulnerabilities/0/affects", None);
    assert!(accepted(&nothing).statements[0].products.is_empty());
}

#[test]
fn a_document_with_too_many_products_is_refused_whole() {
    let affects = |count: usize| {
        let all = vec![json!({ "ref": "lib" }); count];
        with(&document(), "/vulnerabilities/0/affects", Some(json!(all)))
    };
    assert_eq!(read(&affects(49_999)).statements[0].products.len(), 49_999);
    let reason = refused(&affects(50_000));
    assert!(
        reason.contains("more than 50,000 statements and products"),
        "{reason}"
    );
}

#[test]
fn an_invalid_document_is_refused_with_the_place_and_the_reason() {
    let long = json!("a".repeat(2001));
    let twin = json!([{ "type": "library", "bom-ref": "x", "name": "a" },
        { "type": "library", "bom-ref": "x", "name": "b" }]);
    #[rustfmt::skip]
    let cases = [
        ("/version", Some(json!(0)), "version: it must be 1 or higher"),
        ("/version", Some(json!("2")), "version: invalid type"),
        ("/serialNumber", Some(json!("a".repeat(501))), "serialNumber: it has more than 500"),
        ("/metadata/timestamp", Some(json!("12 Nov")), "metadata.timestamp: it is not a time"),
        ("/metadata/supplier", Some(json!("Acme")), "metadata.supplier: invalid type"),
        ("/components/0/name", None, "components[0]: missing field `name`"),
        ("/components/0/purl", Some(long.clone()), "components[0].purl: it has more than 2000"),
        ("/components", Some(twin), "two have the bom-ref `x`"),
        ("/vulnerabilities/0/id", Some(json!("C".repeat(201))), "vulnerabilities[0].id: it has more than 200"),
        ("/vulnerabilities/0/references/0/id", None, "references[0]: missing field `id`"),
        ("/vulnerabilities/0/analysis/state", Some(json!("safe")), "analysis.state: unknown variant `safe`"),
        ("/vulnerabilities/0/analysis/justification", Some(json!("no")), "analysis.justification: unknown variant `no`"),
        ("/vulnerabilities/0/analysis/detail", Some(json!("a\u{0}")), "analysis.detail: it has a character"),
        ("/vulnerabilities/0/analysis/lastUpdated", Some(json!(5)), "analysis.lastUpdated: invalid type"),
        ("/vulnerabilities/0/affects/0/ref", None, "affects[0]: missing field `ref`"),
        ("/vulnerabilities/0/affects/0/versions", Some(json!([{}])), "vulnerabilities[0].affects[0].versions[0]: it needs a version or a range"),
        ("/vulnerabilities/0/affects/0/versions", Some(json!([{ "version": "1", "status": "fixed" }])), "versions[0].status: unknown variant `fixed`"),
    ];
    for (pointer, to, expected) in cases {
        let reason = refused(&with(&document(), pointer, to));
        assert!(
            reason.contains(expected),
            "{pointer}: {reason:?}, not {expected:?}"
        );
    }
    let mut unnamed = with(&document(), "/vulnerabilities/0/id", None);
    unnamed["vulnerabilities"][0]["references"] = json!([]);
    assert_eq!(
        refused(&unnamed),
        "vulnerabilities[0]: it names no vulnerability (`id`)"
    );
}
