//! Each status in each format, the purl and hash of each kind of software, and odd packages; every
//! document is checked against the published schema of its format.

use armoury_httpapi::models::{DecisionScope, DecisionStatus, TriageDecision, VexFormat};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Issued, Statement, document,
    product::{Artifact, Package, Software},
    schema,
};

const DECISION: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00d1);
const SOFTWARE: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a1);
const REASON: &str = "We escape <script> & \"x\"\nand é.";
const LOG4J: &str = "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0";

fn image() -> Artifact {
    Artifact {
        artifact_id: SOFTWARE,
        artifact_type: "image".to_owned(),
        repository: "acme/payments-api".to_owned(),
        digest: format!("sha256:{}", "9f".repeat(32)),
        ecosystem: None,
        version: None,
        url: "https://ghcr.io".to_owned(),
    }
}

fn feed(ecosystem: &str, name: &str, version: &str, digest: String) -> Artifact {
    Artifact {
        artifact_type: "package".to_owned(),
        repository: name.to_owned(),
        digest,
        ecosystem: Some(ecosystem.to_owned()),
        version: Some(version.to_owned()),
        url: "https://feed.example/simple".to_owned(),
        ..image()
    }
}

fn package(name: &str, version: &str, purl: Option<&str>) -> Package {
    Package::new(
        "java-archive".to_owned(),
        name.to_owned(),
        version.to_owned(),
        purl,
    )
}

fn statement(status: DecisionStatus, reason: Option<&str>, fixed_in: &[&str]) -> Statement {
    let mut decision = TriageDecision::new(
        DECISION,
        status,
        DecisionScope::AllPlaces,
        "CVE-2021-44228".to_owned(),
        "priya".to_owned(),
        "2026-12-25T09:00:00Z".parse().unwrap(),
    );
    decision.justification = reason.map(str::to_owned);
    Statement {
        vulnerability_id: "CVE-2021-44228".to_owned(),
        aliases: vec!["GHSA-jfh8-c2jp-5v3q".to_owned(), "DSA-5020-1".to_owned()],
        software: Software::try_from(image()).unwrap(),
        packages: vec![package("log4j-core", "2.17.0", Some(LOG4J))],
        fixed_in: fixed_in.iter().map(|&version| version.to_owned()).collect(),
        decision,
    }
}

/// The valid OpenVEX and CycloneDX documents of `statements`.
fn documents(statements: &[Statement]) -> (Value, Value) {
    let issued = Issued {
        id: Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00e1),
        at: "2026-12-25T10:00:00Z".parse().unwrap(),
    };
    let openvex = document(VexFormat::Openvex, statements, issued).unwrap();
    schema::openvex(&openvex).unwrap();
    let cyclonedx = document(VexFormat::Cyclonedx, statements, issued).unwrap();
    schema::cyclonedx(&cyclonedx).unwrap();
    (openvex, cyclonedx)
}

#[test]
fn a_document_has_its_author_time_ids_and_products() {
    let planned = statement(DecisionStatus::FixPlanned, None, &["2.17.2"]);
    let (openvex, cyclonedx) = documents(&[planned]);
    let digest = "9f".repeat(32);
    let purl =
        format!("pkg:oci/payments-api@sha256%3A{digest}?repository_url=ghcr.io/acme/payments-api");
    let id = "urn:uuid:01930000-0000-7000-8000-0000000000e1";
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        openvex,
        json!({
            "@context": "https://openvex.dev/ns/v0.2.0", "@id": id, "author": "Armoury",
            "timestamp": "2026-12-25T10:00:00Z", "version": 1,
            "tooling": format!("Armoury {version}"),
            "statements": [{
                "vulnerability": { "name": "CVE-2021-44228",
                    "aliases": ["GHSA-jfh8-c2jp-5v3q", "DSA-5020-1"] },
                "timestamp": "2026-12-25T09:00:00Z",
                "products": [{ "@id": purl, "hashes": { "sha-256": digest },
                    "subcomponents": [{ "@id": LOG4J }] }],
                "status": "affected",
                "action_statement": "Update log4j-core to 2.17.2",
                "status_notes": format!(
                    "Armoury status fix_planned, decided by priya (audit trail entry {DECISION})"
                ),
            }],
        })
    );
    let package_ref = format!("{SOFTWARE}/{LOG4J}");
    assert_eq!(
        cyclonedx,
        json!({
            "bomFormat": "CycloneDX", "specVersion": "1.6", "serialNumber": id, "version": 1,
            "metadata": { "timestamp": "2026-12-25T10:00:00Z",
                "tools": { "components": [
                    { "type": "application", "name": "Armoury", "version": version }] },
                "authors": [{ "name": "Armoury" }] },
            "components": [{ "type": "container", "bom-ref": SOFTWARE,
                "name": "acme/payments-api", "version": format!("sha256:{digest}"), "purl": purl,
                "hashes": [{ "alg": "SHA-256", "content": digest }],
                "components": [{ "type": "library", "bom-ref": package_ref, "name": "log4j-core",
                    "version": "2.17.0", "purl": LOG4J }] }],
            "vulnerabilities": [{
                "id": "CVE-2021-44228",
                "source": { "name": "CVE",
                    "url": "https://www.cve.org/CVERecord?id=CVE-2021-44228" },
                "references": [
                    { "id": "GHSA-jfh8-c2jp-5v3q", "source": { "name": "GHSA",
                        "url": "https://github.com/advisories/GHSA-jfh8-c2jp-5v3q" } },
                    { "id": "DSA-5020-1", "source": { "name": "DSA" } }],
                "recommendation": "Update log4j-core to 2.17.2",
                "analysis": { "state": "exploitable", "response": ["update"],
                    "detail": "Update log4j-core to 2.17.2",
                    "lastUpdated": "2026-12-25T09:00:00Z" },
                "affects": [{ "ref": package_ref }],
                "properties": [
                    { "name": "armoury:triage_status", "value": "fix_planned" },
                    { "name": "armoury:decided_by", "value": "priya" },
                    { "name": "armoury:decision_id", "value": DECISION }],
            }],
        })
    );
}

/// The mapping table of architecture.md "VEX export".
#[test]
fn each_status_maps_to_each_format_and_is_kept() {
    use DecisionStatus::{Accepted, FixPlanned, Mitigated, NotAffected};
    let accepted = format!("The risk is accepted and no fix is planned. Reason: {REASON}");
    let unknown = "A fix is planned. No fixed version of log4j-core is known yet.";
    let update = "Update log4j-core to 2.17.2";
    let either = "Update log4j-core to 2.17.2 or 2.18.0";
    let two = ["2.17.2", "2.18.0"];
    let (affected, exploitable) = ("affected", "exploitable");
    let none = Value::Null;
    #[rustfmt::skip]
    let cases = [
        // status, reason, fixed in | OpenVEX status, text | CycloneDX state, response, detail, recommendation
        (NotAffected, Some(REASON), &two[..1], "not_affected", REASON, "not_affected", none.clone(), REASON, none.clone()),
        (Mitigated, Some(REASON), &two[..1], affected, REASON, exploitable, json!(["workaround_available"]), REASON, none.clone()),
        (Accepted, Some(REASON), &two[..1], affected, accepted.as_str(), exploitable, json!(["will_not_fix"]), REASON, none.clone()),
        (FixPlanned, Some(REASON), &two[..1], affected, REASON, exploitable, json!(["update"]), REASON, json!(update)),
        (FixPlanned, None, &two[..1], affected, update, exploitable, json!(["update"]), update, json!(update)),
        (FixPlanned, None, &two[..], affected, either, exploitable, json!(["update"]), either, json!(either)),
        (FixPlanned, None, &two[..0], affected, unknown, exploitable, none.clone(), unknown, json!(unknown)),
    ];
    for (status, reason, fixed_in, vex, text, state, response, detail, recommendation) in cases {
        let (openvex, cyclonedx) = documents(&[statement(status, reason, fixed_in)]);
        let stated = &openvex["statements"][0];
        let (said, other) = if vex == "not_affected" {
            ("impact_statement", "action_statement")
        } else {
            ("action_statement", "impact_statement")
        };
        assert_eq!(stated["status"], vex, "{status}");
        assert_eq!(stated[said], text, "{status}");
        assert_eq!(stated.get(other), None, "{status}");
        assert_eq!(stated.get("justification"), None, "{status}: never guessed");
        let notes = stated["status_notes"].as_str().unwrap();
        assert!(
            notes.starts_with(&format!("Armoury status {status}, ")),
            "{notes}"
        );

        let found = &cyclonedx["vulnerabilities"][0];
        assert_eq!(found["analysis"]["state"], state, "{status}");
        assert_eq!(found["analysis"]["response"], response, "{status}");
        assert_eq!(found["analysis"]["detail"], detail, "{status}");
        assert_eq!(found["analysis"].get("justification"), None, "{status}");
        assert_eq!(found["recommendation"], recommendation, "{status}");
        assert_eq!(found["properties"][0]["value"], status.to_string());
    }
}

#[test]
fn each_kind_of_software_has_its_purl_and_the_hash_under_its_algorithm() {
    let (sha1, sha256, sha512) = ("ab".repeat(20), "cd".repeat(32), "ef".repeat(64));
    let on = |url: &str, artifact_type: &str| Artifact {
        url: url.to_owned(),
        artifact_type: artifact_type.to_owned(),
        digest: format!("sha256:{sha256}"),
        ..image()
    };
    let oci = |host: &str| {
        format!("pkg:oci/payments-api@sha256%3A{sha256}?repository_url={host}/acme/payments-api")
    };
    let of = |ecosystem, name, version, algorithm: &str, hash: &str| {
        feed(ecosystem, name, version, format!("{algorithm}:{hash}"))
    };
    let cases = [
        (
            on("https://ghcr.io/", "image"),
            oci("ghcr.io"),
            "sha-256",
            "SHA-256",
            &sha256,
            "container",
        ),
        (
            on("https://registry-1.docker.io", "image"),
            oci("docker.io"),
            "sha-256",
            "SHA-256",
            &sha256,
            "container",
        ),
        (
            on("https://hub.docker.com/acme", "oci_artifact"),
            oci("docker.io"),
            "sha-256",
            "SHA-256",
            &sha256,
            "application",
        ),
        (
            on("http://registry.local:5000", "image"),
            oci("registry.local%3A5000"),
            "sha-256",
            "SHA-256",
            &sha256,
            "container",
        ),
        (
            of("npm", "@acme/billing", "2.3.1", "sha512", &sha512),
            "pkg:npm/%40acme/billing@2.3.1".to_owned(),
            "sha-512",
            "SHA-512",
            &sha512,
            "library",
        ),
        (
            of("npm", "left-pad", "1.0.0", "sha1", &sha1),
            "pkg:npm/left-pad@1.0.0".to_owned(),
            "sha1",
            "SHA-1",
            &sha1,
            "library",
        ),
        (
            of("maven", "org.acme.pay:core", "1.0", "sha256", &sha256),
            "pkg:maven/org.acme.pay/core@1.0".to_owned(),
            "sha-256",
            "SHA-256",
            &sha256,
            "library",
        ),
        (
            of("pypi", "Zope.Interface", "1!7.0+local", "sha256", &sha256),
            "pkg:pypi/zope-interface@1%217.0%2Blocal".to_owned(),
            "sha-256",
            "SHA-256",
            &sha256,
            "library",
        ),
        (
            of("cargo", "serde", "1.0.0", "sha256", &sha256),
            "pkg:cargo/serde@1.0.0".to_owned(),
            "sha-256",
            "SHA-256",
            &sha256,
            "library",
        ),
        (
            of(
                "go",
                "github.com/Acme/pay",
                "v2.0.0+incompatible",
                "sha256",
                &sha256,
            ),
            "pkg:golang/github.com/Acme/pay@v2.0.0%2Bincompatible".to_owned(),
            "sha-256",
            "SHA-256",
            &sha256,
            "library",
        ),
    ];
    for (artifact, purl, openvex_name, cyclonedx_name, hash, kind) in cases {
        let one = Statement {
            software: Software::try_from(artifact).unwrap(),
            ..statement(DecisionStatus::NotAffected, Some(REASON), &[])
        };
        let (openvex, cyclonedx) = documents(&[one]);
        let product = &openvex["statements"][0]["products"][0];
        assert_eq!(product["@id"], purl);
        assert_eq!(product["hashes"], json!({ openvex_name: hash }), "{purl}");
        let component = &cyclonedx["components"][0];
        assert_eq!(component["purl"], purl);
        assert_eq!(component["type"], kind, "{purl}");
        assert_eq!(
            component["hashes"],
            json!([{ "alg": cyclonedx_name, "content": hash }])
        );
    }
    for (ecosystem, digest) in [
        ("nuget", format!("sha256:{sha256}")),
        ("npm", "md5:00".to_owned()),
    ] {
        assert!(Software::try_from(feed(ecosystem, "a", "1", digest)).is_err());
    }
}

#[test]
fn odd_packages_give_valid_documents() {
    let of = |packages: Vec<Package>| {
        documents(&[Statement {
            packages,
            ..statement(DecisionStatus::Accepted, Some(REASON), &[])
        }])
    };
    let ids = |document: &Value| {
        document["statements"][0]["products"][0]["subcomponents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|part| part["@id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };

    // No purl, and no version.
    let (openvex, cyclonedx) = of(vec![package("my tool", "", None)]);
    assert_eq!(ids(&openvex), ["pkg:generic/my%20tool"]);
    let part = &cyclonedx["components"][0]["components"][0];
    assert_eq!(part["name"], "my tool");
    assert_eq!((part.get("purl"), part.get("version")), (None, None));

    // A generic purl equals the one of another copy.
    let (openvex, _) = of(vec![
        package("lib", "1.0", None),
        package("lib", "1.0", Some("pkg:generic/lib@1.0")),
    ]);
    assert_eq!(ids(&openvex), ["pkg:generic/lib@1.0"]);

    // An epoch and a `+` in the version; the qualifiers and the subpath are not stated.
    let (openvex, _) = of(vec![package("lib", "1:2.0+deb1", None)]);
    assert_eq!(ids(&openvex), ["pkg:generic/lib@1%3A2.0%2Bdeb1"]);
    let deb = "pkg:deb/debian/lib@1%3A2.0%2Bdeb1";
    let (openvex, _) = of(vec![package(
        "lib",
        "1:2.0+deb1",
        Some(&format!("{deb}?arch=amd64#usr/lib")),
    )]);
    assert_eq!(ids(&openvex), [deb]);

    // Two purls in one place are one statement about both.
    let shaded = "pkg:maven/com.acme/log4j-core@2.17.0";
    let (openvex, cyclonedx) = of(vec![
        package("log4j-core", "2.17.0", Some(LOG4J)),
        package("log4j-core", "2.17.0", Some(shaded)),
    ]);
    assert_eq!(ids(&openvex), [LOG4J, shaded]);
    assert_eq!(openvex["statements"].as_array().unwrap().len(), 1);
    let affects = &cyclonedx["vulnerabilities"][0]["affects"];
    assert_eq!(
        affects,
        &json!([{ "ref": format!("{SOFTWARE}/{LOG4J}") }, { "ref": format!("{SOFTWARE}/{shaded}") }])
    );
}

/// One registry behind two connections: two artifacts with one purl, and one decision.
#[test]
fn software_behind_two_connections_is_one_openvex_statement() {
    let first = statement(DecisionStatus::Accepted, Some(REASON), &[]);
    let mut again = first.clone();
    again.software.id = Uuid::from_u128(2);
    let mut elsewhere = first.clone();
    elsewhere.software.id = Uuid::from_u128(3);
    elsewhere.software.purl = "pkg:oci/other@sha256%3A00".to_owned();
    let (openvex, cyclonedx) = documents(&[first, elsewhere, again]);
    assert_eq!(openvex["statements"].as_array().unwrap().len(), 2);
    assert_eq!(cyclonedx["vulnerabilities"].as_array().unwrap().len(), 3);
}

#[test]
fn a_component_that_two_statements_name_is_there_one_time() {
    let first = statement(DecisionStatus::Accepted, Some(REASON), &[]);
    let second = Statement {
        vulnerability_id: "GHSA-aaaa-bbbb-cccc".to_owned(),
        aliases: Vec::new(),
        ..first.clone()
    };
    let (openvex, cyclonedx) = documents(&[first, second]);
    assert_eq!(
        openvex["statements"][1]["vulnerability"],
        json!({ "name": "GHSA-aaaa-bbbb-cccc" })
    );
    assert_eq!(cyclonedx["components"].as_array().unwrap().len(), 1);
    let parts = cyclonedx["components"][0]["components"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    let found = cyclonedx["vulnerabilities"].as_array().unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].get("references"), None);
}

/// The schemas refuse something, so a pass means more than that the check ran.
#[test]
fn the_schemas_refuse_a_wrong_document() {
    let (mut openvex, mut cyclonedx) =
        documents(&[statement(DecisionStatus::Accepted, Some(REASON), &[])]);
    openvex["statements"][0]["products"][0]["@id"] = json!("not an IRI");
    assert!(schema::openvex(&openvex).is_err());
    cyclonedx["vulnerabilities"][0]["analysis"]["state"] = json!("accepted");
    assert!(schema::cyclonedx(&cyclonedx).is_err());
}
