//! The scope manifest rules (architecture "Offline feed bundles", item 5), its caps, and its entries
//! as the OSV queries of the online fleet mode.

use serde_json::{Value, json};

use super::Change;
use crate::{
    enrichment::osv::Query,
    feeds::bundle::{
        create::read_scope,
        scope::{PackageQuery, SCOPE_LIMIT, Scope, is_id},
    },
    tools::RunFolder,
};

fn scope() -> Value {
    json!({
        "format": "armoury-bundle-scope", "format_version": 1, "created_at": "2026-12-12T00:00:00Z",
        "osv_mode": "fleet", "cve_list_base": "2026-12-10",
        "packages": [{ "package": { "purl": "pkg:npm/lib@1.0.0" } },
            { "package": { "name": "musl", "ecosystem": "Alpine:v3.19" }, "version": "1.2.4-r2" }],
        "vulnerability_ids": ["CVE-2026-0001", "openSUSE-SU-2024:0001-1"],
    })
}

fn scope_with(change: impl Fn(&mut Value)) -> Result<Scope, String> {
    let mut value = scope();
    change(&mut value);
    Scope::parse(value.to_string().as_bytes())
}

#[test]
fn a_scope_that_breaks_a_rule_is_refused() {
    let read = scope_with(|_| {}).unwrap();
    assert_eq!(read.base().unwrap().to_string(), "2026-12-10");
    let refused: [Change; 20] = [
        ("an unknown field", &|s| {
            s["host"] = json!("registry.internal")
        }),
        ("an unknown package field", &|s| {
            s["packages"][0]["package"]["host"] = json!("registry.internal")
        }),
        ("a created_at that is not a time", &|s| {
            s["created_at"] = json!("today")
        }),
        ("a purl with qualifiers", &|s| {
            s["packages"][0]["package"]["purl"] = json!("pkg:npm/lib@1?a=b")
        }),
        ("a purl with a subpath", &|s| {
            s["packages"][0]["package"]["purl"] = json!("pkg:npm/lib@1#x")
        }),
        ("a purl and a name", &|s| {
            s["packages"][0]["package"]["name"] = json!("lib")
        }),
        ("a package without a version", &|s| {
            s["packages"][1].as_object_mut().unwrap().remove("version");
        }),
        ("an ID that is a path", &|s| {
            s["vulnerability_ids"][0] = json!("A/../b")
        }),
        ("a base that is not a date", &|s| {
            s["cve_list_base"] = json!("2026-12-1")
        }),
        ("a full mirror with packages", &|s| {
            s["osv_mode"] = json!("full")
        }),
        ("a full mirror with IDs only", &|s| {
            s["osv_mode"] = json!("full");
            s["packages"] = json!([]);
        }),
        ("an ids scope with packages", &|s| {
            s["osv_mode"] = json!("ids")
        }),
        ("an unknown OSV mode", &|s| s["osv_mode"] = json!("mirror")),
        ("a base in the basic date form", &|s| {
            s["cve_list_base"] = json!("20261210")
        }),
        ("a later version", &|s| s["format_version"] = json!(2)),
        ("a purl with a version beside it", &|s| {
            s["packages"][0]["version"] = json!("1.0.0")
        }),
        ("a purl with a control character", &|s| {
            s["packages"][0]["package"]["purl"] = json!("pkg:npm/li\x1bb@1.0.0")
        }),
        ("a name with a control character", &|s| {
            s["packages"][1]["package"]["name"] = json!("mu\nsl")
        }),
        ("an ecosystem with a control character", &|s| {
            s["packages"][1]["package"]["ecosystem"] = json!("Alpine:v3.19\x1b[2K")
        }),
        ("a version with a control character", &|s| {
            s["packages"][1]["version"] = json!("1.2.4-r2\r")
        }),
    ];
    for (what, change) in refused {
        assert!(scope_with(change).is_err(), "{what}");
    }
    // Story 4.12: an `ids` scope lists vulnerability IDs only.
    let ids = scope_with(|s| {
        s["osv_mode"] = json!("ids");
        s["packages"] = json!([]);
    })
    .unwrap();
    assert_eq!(ids.vulnerability_ids.len(), 2);
}

#[test]
fn a_scope_lists_at_most_250000_packages_and_ids() {
    let ids = |count: usize| json!(vec!["A"; count]);
    scope_with(|s| s["vulnerability_ids"] = ids(250_000)).unwrap();
    assert!(scope_with(|s| s["vulnerability_ids"] = ids(250_001)).is_err());
    let packages = |count: usize| json!(vec![scope()["packages"][1].clone(); count]);
    scope_with(|s| s["packages"] = packages(250_000)).unwrap();
    assert!(scope_with(|s| s["packages"] = packages(250_001)).is_err());
}

#[test]
fn a_scope_file_is_at_most_64_mib() {
    let folder = RunFolder::create(&std::env::temp_dir(), "armoury-bundle-test-").unwrap();
    assert_eq!(SCOPE_LIMIT, 64 << 20);
    let path = folder.path().join("scope.json");
    // A valid scope padded with whitespace: only the size cap can refuse it.
    let padded = |size: u64| {
        let mut bytes = scope().to_string().into_bytes();
        bytes.resize(usize::try_from(size).unwrap(), b' ');
        std::fs::write(&path, bytes).unwrap();
    };
    padded(SCOPE_LIMIT);
    read_scope(&path).unwrap();
    padded(SCOPE_LIMIT + 1);
    let refused = read_scope(&path).unwrap_err().to_string();
    assert!(refused.contains("larger than"), "{refused}");
}

#[test]
fn a_scope_entry_is_the_query_that_the_fleet_mode_sends() {
    for query in [
        Query::Purl("pkg:npm/lib@1.0.0".to_owned()),
        Query::Package {
            ecosystem: "Alpine:v3.19".to_owned(),
            name: "musl".to_owned(),
            version: "1.2.4-r2".to_owned(),
        },
    ] {
        let entry = PackageQuery::of(&query).unwrap();
        assert_eq!(serde_json::to_value(&entry).unwrap(), query.json(None));
        assert_eq!(entry.query().unwrap(), query);
    }
    assert!(PackageQuery::of(&Query::Purl("pkg:npm/lib@1?a=b".to_owned())).is_none());
    assert!(is_id("RHSA-2024:1234") && is_id("GO-2026-0001"));
    assert!(!is_id("") && !is_id(".hidden") && !is_id("a/b") && !is_id("a b"));
}
