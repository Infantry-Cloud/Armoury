//! Unit tests of the published-package rule, on the entries Syft 1.57.2 gives for a `.crate` and
//! a Go module zip (the fields are copied from its real `syft-json` output).

use serde_json::{Value, json};

use super::{super::syft::parse, *};
use crate::inventory::packages::{Cargo, Go};

/// A `syft-json` document of `artifacts`, as bytes.
fn sbom(artifacts: Value) -> Vec<u8> {
    let document = json!({
        "artifacts": artifacts,
        "artifactRelationships": [],
        "source": { "id": "db6d61177d7d2ce4", "name": "app", "version": "1.0.0", "type": "directory" },
        "descriptor": { "name": "syft", "version": "1.57.2" },
        "schema": { "version": "16.1.0" },
    });
    serde_json::to_vec_pretty(&document).unwrap()
}

/// Syft's entry of a `Cargo.lock` crate; the crate itself has no source and so no purl.
fn locked(id: &str, name: &str, version: &str, purl: &str) -> Value {
    json!({
        "id": id, "name": name, "version": version, "type": "rust-crate",
        "foundBy": "rust-cargo-lock-cataloger",
        "locations": [{ "path": "/app-1.0.0/Cargo.lock", "accessPath": "/app-1.0.0/Cargo.lock" }],
        "licenses": [], "language": "rust",
        "cpes": [{ "cpe": format!("cpe:2.3:a:{name}:{name}:{version}:*:*:*:*:rust:*:*"), "source": "syft-generated" }],
        "purl": purl, "metadataType": "rust-cargo-lock-entry",
        "metadata": { "name": name, "version": version, "source": "", "checksum": "", "dependencies": [] },
    })
}

/// Syft's entry of a Go module from `go.mod`: a requirement, or the module itself without a version.
fn module(id: &str, name: &str, version: &str, purl: &str) -> Value {
    json!({
        "id": id, "name": name, "version": version, "type": "go-module",
        "foundBy": "go-module-file-cataloger", "locations": [], "licenses": [], "language": "go",
        "cpes": [], "purl": purl, "metadataType": "go-module-entry", "metadata": {},
    })
}

fn artifacts(bytes: &[u8]) -> Vec<Value> {
    let document: Value = serde_json::from_slice(bytes).unwrap();
    document["artifacts"].as_array().unwrap().clone()
}

/// The entries of the published package that Grype can match: its purl, name and version.
fn matchable<'a>(entries: &'a [Value], published: &Published) -> Vec<&'a Value> {
    entries
        .iter()
        .filter(|entry| entry["purl"] == published.purl.as_str())
        .inspect(|entry| {
            assert_eq!(entry["name"], published.name.as_str());
            assert_eq!(entry["version"], published.version.as_str());
            assert_eq!(entry["type"], published.package_type);
        })
        .collect()
}

#[test]
fn an_sbom_that_lists_the_published_package_is_syfts_own_bytes() {
    let time = locked(
        "4d73d18ccc0673f8",
        "time",
        "0.1.43",
        "pkg:cargo/time@0.1.43",
    );
    let bytes = sbom(json!([time]));
    let published = Cargo::published("time", "0.1.43");
    let (stored, supplied) = supply(bytes.clone(), Some(&published)).unwrap();
    assert_eq!(supplied, Supplied::None);
    assert_eq!(supplied.as_str(), "none");
    assert_eq!(stored, bytes, "not written again");
}

#[test]
fn an_entry_without_a_purl_is_completed_and_no_second_entry_is_added() {
    let bytes = sbom(json!([
        locked("a631e0817066c307", "app", "1.0.0", ""),
        locked(
            "4d73d18ccc0673f8",
            "time",
            "0.1.43",
            "pkg:cargo/time@0.1.43"
        ),
    ]));
    let published = Cargo::published("app", "1.0.0");
    let (stored, supplied) = supply(bytes, Some(&published)).unwrap();
    assert_eq!(supplied, Supplied::Completed);
    assert_eq!(supplied.as_str(), "completed");
    let entries = artifacts(&stored);
    assert_eq!(entries.len(), 2);
    let own = matchable(&entries, &published);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0]["id"], "a631e0817066c307", "its relationships hold");
    assert_eq!(own[0]["foundBy"], FOUND_BY);
    assert_eq!(own[0]["metadataType"], "rust-cargo-lock-entry");
    assert_eq!(
        entries[1],
        locked(
            "4d73d18ccc0673f8",
            "time",
            "0.1.43",
            "pkg:cargo/time@0.1.43"
        ),
        "Syft's other entries stay as they are"
    );
}

#[test]
fn an_entry_with_an_unknown_version_is_completed() {
    let text = "golang.org/x/text";
    let unknown = module(
        "f2f66d681cf42f2a",
        text,
        "UNKNOWN",
        "pkg:golang/golang.org/x/text",
    );
    let published = Go::published(text, "v0.3.5");
    let (stored, supplied) = supply(sbom(json!([unknown])), Some(&published)).unwrap();
    assert_eq!(supplied, Supplied::Completed);
    let entries = artifacts(&stored);
    assert_eq!(entries.len(), 1);
    let own = matchable(&entries, &published);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0]["id"], "f2f66d681cf42f2a");
    assert_eq!(own[0]["foundBy"], FOUND_BY);
}

#[test]
fn an_absent_package_is_added_once_and_is_indexed() {
    let text = module(
        "6f65c3b29ac75b26",
        "golang.org/x/text",
        "v0.3.5",
        "pkg:golang/golang.org/x/text@v0.3.5",
    );
    let published = Go::published("example.com/App", "v1.0.0");
    for listed in [json!([]), json!([text])] {
        let before = listed.as_array().unwrap().len();
        let (stored, supplied) = supply(sbom(listed), Some(&published)).unwrap();
        assert_eq!(supplied, Supplied::Added);
        assert_eq!(supplied.as_str(), "added");
        let entries = artifacts(&stored);
        assert_eq!(entries.len(), before + 1);
        let own = matchable(&entries, &published);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0]["foundBy"], FOUND_BY);
        let id = own[0]["id"].as_str().unwrap();
        assert!(
            id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{id}"
        );
        // The package index and the count come from the stored bytes.
        let generated = parse(stored.clone()).unwrap();
        assert_eq!(generated.bytes, stored);
        assert_eq!(generated.packages.len(), before + 1);
        let purl = Some("pkg:golang/example.com/App@v1.0.0");
        let indexed = generated
            .packages
            .iter()
            .find(|package| package.purl.as_deref() == purl);
        let indexed = indexed.unwrap();
        assert_eq!(indexed.name, "example.com/App");
        assert_eq!(indexed.version, "v1.0.0");
        assert_eq!(indexed.package_type, "go-module");
    }
}

#[test]
fn another_version_or_type_of_the_name_is_not_the_published_package() {
    let mut npm = locked("1111111111111111", "app", "1.0.0", "");
    npm["type"] = json!("npm");
    let listed = json!([locked("2222222222222222", "app", "0.9.0", ""), npm]);
    let bytes = sbom(listed.clone());
    let published = Cargo::published("app", "1.0.0");
    let (stored, supplied) = supply(bytes, Some(&published)).unwrap();
    assert_eq!(supplied, Supplied::Added);
    let entries = artifacts(&stored);
    assert_eq!(entries[..2], listed.as_array().unwrap()[..]);
    assert_eq!(matchable(&entries, &published).len(), 1);
}

#[test]
fn the_same_input_gives_the_same_bytes_and_a_second_pass_changes_nothing() {
    let cases = [
        (sbom(json!([])), Cargo::published("app", "0.9.0")),
        (
            sbom(json!([locked("a631e0817066c307", "app", "1.0.0", "")])),
            Cargo::published("app", "1.0.0"),
        ),
    ];
    for (bytes, published) in cases {
        let (first, supplied) = supply(bytes.clone(), Some(&published)).unwrap();
        let (second, _) = supply(bytes.clone(), Some(&published)).unwrap();
        assert_ne!(supplied, Supplied::None);
        assert_ne!(first, bytes);
        assert_eq!(first, second, "{supplied:?}");
        let (again, supplied) = supply(first.clone(), Some(&published)).unwrap();
        assert_eq!(supplied, Supplied::None);
        assert_eq!(again, first);
    }
    let (added, _) = supply(sbom(json!([])), Some(&Cargo::published("app", "0.9.0"))).unwrap();
    let (other, _) = supply(sbom(json!([])), Some(&Cargo::published("app", "0.9.1"))).unwrap();
    assert_ne!(
        artifacts(&added)[0]["id"],
        artifacts(&other)[0]["id"],
        "the ID follows the purl"
    );
}

#[test]
fn a_connector_that_publishes_nothing_more_leaves_the_bytes_untouched() {
    // A registry, npm, PyPI or Maven artifact: Syft's output is not even read here.
    for bytes in [
        sbom(json!([locked("a631e0817066c307", "app", "1.0.0", "")])),
        b"not json".to_vec(),
    ] {
        let (stored, supplied) = supply(bytes.clone(), None).unwrap();
        assert_eq!(supplied, Supplied::None);
        assert_eq!(stored, bytes);
    }
}

#[test]
fn output_that_is_no_syft_json_document_is_an_error() {
    let published = Cargo::published("app", "1.0.0");
    assert!(supply(b"not json".to_vec(), Some(&published)).is_err());
    assert!(supply(br#"{"artifacts":{}}"#.to_vec(), Some(&published)).is_err());
}
