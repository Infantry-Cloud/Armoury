//! The manifest rules (architecture "Offline feed bundles", item 3) and the cap on a delta's files.

use serde_json::{Value, json};

use super::Change;
use crate::feeds::bundle::manifest::Manifest;

fn file(path: &str) -> Value {
    json!({ "path": path, "size": 3, "checksum": format!("sha256:{}", "a".repeat(64)) })
}

fn component(name: &str, files: Vec<Value>) -> Value {
    json!({ "name": name, "source": "https://example.test/x", "version": "1",
        "published": "2026-12-10T00:00:00Z", "retrieved_at": "2026-12-12T00:00:00Z", "files": files })
}

fn manifest() -> Value {
    let mut cve_list = component("cve_list", vec![file("components/cve_list/d.zip")]);
    cve_list["kind"] = json!("delta");
    cve_list["base"] = json!("2026-12-10");
    cve_list["version"] = json!("2026-12-12");
    let mut osv = component("osv", vec![file("components/osv/fleet.zip")]);
    osv["mode"] = json!("fleet");
    json!({
        "format": "armoury-feed-bundle", "format_version": 1,
        "created_at": "2026-12-12T00:00:00Z", "created_by": "armoury 0.1.0",
        "scope": { "checksum": format!("sha256:{}", "b".repeat(64)), "osv_mode": "fleet",
            "cve_list_base": "2026-12-10" },
        "components": [
            component("grype_db", vec![file("components/grype_db/db.tar.zst")]),
            component("kev", vec![file("components/kev/kev.json")]),
            component("epss", vec![file("components/epss/epss.csv.gz")]),
            cve_list, osv,
            component("end_of_life", vec![file("components/end_of_life/products-full.json")]),
        ],
    })
}

/// A CVE List baseline component of 2026-12-12.
fn baseline() -> Value {
    let mut cve_list = component("cve_list", vec![file("components/cve_list/b.zip")]);
    cve_list["kind"] = json!("baseline");
    cve_list["version"] = json!("2026-12-12");
    cve_list
}

fn manifest_with(change: impl Fn(&mut Value)) -> Result<Manifest, String> {
    let mut value = manifest();
    change(&mut value);
    Manifest::parse(value.to_string().as_bytes())
}

#[test]
fn a_manifest_that_breaks_a_rule_is_refused() {
    manifest_with(|_| {}).unwrap();
    // The text rule's length limit is inclusive.
    manifest_with(|m| m["components"][1]["version"] = json!("1".repeat(2048))).unwrap();
    let refused: [Change; 41] = [
        ("a created_at that is not a time", &|m| {
            m["created_at"] = json!("today")
        }),
        ("a blank version", &|m| {
            m["components"][1]["version"] = json!(" ")
        }),
        ("a version of 2049 bytes", &|m| {
            m["components"][1]["version"] = json!("1".repeat(2049))
        }),
        ("an unknown field", &|m| m["extra"] = json!(1)),
        ("an unknown component field", &|m| {
            m["components"][0]["extra"] = json!(1)
        }),
        ("an unknown file field", &|m| {
            m["components"][0]["files"][0]["extra"] = json!(1)
        }),
        ("an unknown scope field", &|m| {
            m["scope"]["extra"] = json!(1)
        }),
        ("a scope checksum that is not sha256:<hex>", &|m| {
            m["scope"]["checksum"] = json!("sha256:abc")
        }),
        ("a created_by with a control character", &|m| {
            m["created_by"] = json!("armoury\n0.1.0")
        }),
        ("a path listed twice", &|m| {
            m["components"][3]["files"] = json!([
                file("components/cve_list/d.zip"),
                file("components/cve_list/d.zip")
            ]);
        }),
        ("two OSV files", &|m| {
            m["components"][4]["files"] = json!([
                file("components/osv/fleet.zip"),
                file("components/osv/b.zip")
            ]);
        }),
        ("format version 2", &|m| m["format_version"] = json!(2)),
        ("a source with a control character", &|m| {
            m["components"][1]["source"] = json!("https://example.test/\x1b[2K")
        }),
        ("a KEV component without a file", &|m| {
            m["components"][1]["files"] = json!([])
        }),
        ("a CVE List delta version in the basic date form", &|m| {
            m["components"][3]["version"] = json!("20261212")
        }),
        ("a scope and delta base in the basic date form", &|m| {
            m["scope"]["cve_list_base"] = json!("20261210");
            m["components"][3]["base"] = json!("20261210");
        }),
        // A baseline has no base, so only the scope's own date rule can refuse this one.
        (
            "a scope base in the basic date form beside a baseline",
            &|m| {
                m["components"][3] = baseline();
                m["scope"]["cve_list_base"] = json!("20261210");
            },
        ),
        ("another format", &|m| m["format"] = json!("tar")),
        ("an unknown component", &|m| {
            m["components"][1]["name"] = json!("eol")
        }),
        ("an end_of_life component without a file", &|m| {
            m["components"][5]["files"] = json!([])
        }),
        ("an end_of_life component before osv", &|m| {
            m["components"].as_array_mut().unwrap().swap(4, 5);
        }),
        ("a kind on end_of_life", &|m| {
            m["components"][5]["kind"] = json!("baseline")
        }),
        ("a missing component", &|m| {
            m["components"].as_array_mut().unwrap().pop();
        }),
        ("a delta without a base", &|m| {
            m["components"][3]["base"] = Value::Null
        }),
        ("a mode on KEV", &|m| {
            m["components"][1]["mode"] = json!("fleet")
        }),
        ("a file outside its folder", &|m| {
            m["components"][1]["files"][0]["path"] = json!("components/epss/kev.json");
        }),
        ("a path with ..", &|m| {
            m["components"][1]["files"][0]["path"] = json!("components/kev/..");
        }),
        ("an upper-case checksum", &|m| {
            m["components"][1]["files"][0]["checksum"] =
                json!(format!("sha256:{}", "A".repeat(64)));
        }),
        ("two Grype DB files", &|m| {
            m["components"][0]["files"] =
                json!([file("components/grype_db/a"), file("components/grype_db/b")]);
        }),
        ("a time that is not a time", &|m| {
            m["components"][2]["published"] = json!("today")
        }),
        ("a retrieved_at that is not a time", &|m| {
            m["components"][2]["retrieved_at"] = json!("today")
        }),
        ("a version with a control character", &|m| {
            m["components"][1]["version"] = json!("2026.12.10\x1b[2K")
        }),
        ("OSV in another mode than the scope's", &|m| {
            m["components"][4]["mode"] = json!("full")
        }),
        ("ids OSV beside a fleet scope", &|m| {
            m["components"][4]["mode"] = json!("ids")
        }),
        ("an unknown OSV mode", &|m| {
            m["scope"]["osv_mode"] = json!("mirror");
            m["components"][4]["mode"] = json!("mirror");
        }),
        ("a delta from another base than the scope's", &|m| {
            m["components"][3]["base"] = json!("2026-12-09")
        }),
        ("a delta without a scope", &|m| {
            m["scope"] = Value::Null;
            m["components"][4]["mode"] = json!("full");
        }),
        ("fleet OSV without a scope", &|m| {
            m["scope"] = Value::Null;
            m["components"][3] = baseline();
        }),
        ("a CVE List delta version that is no date", &|m| {
            m["components"][3]["version"] = json!("1")
        }),
        ("a CVE List delta version before its base", &|m| {
            m["components"][3]["version"] = json!("2026-12-09")
        }),
        ("a CVE List baseline version that is no date", &|m| {
            m["scope"] = Value::Null;
            m["components"][3] = baseline();
            m["components"][3]["version"] = json!("2026-12-12T00:00:00Z");
            m["components"][4]["mode"] = json!("full");
        }),
    ];
    for (what, change) in refused {
        assert!(manifest_with(change).is_err(), "{what}");
    }
    manifest_with(|m| {
        m["scope"] = Value::Null;
        m["components"][3] = baseline();
        m["components"][4]["mode"] = json!("full");
    })
    .unwrap();
    manifest_with(|m| m["components"][3] = baseline()).unwrap();
    // Story 4.12: an `ids` scope and its `ids` OSV component.
    manifest_with(|m| {
        m["scope"]["osv_mode"] = json!("ids");
        m["components"][4]["mode"] = json!("ids");
        m["components"][4]["files"] = json!([file("components/osv/ids.zip")]);
    })
    .unwrap();
    // A delta of the base day itself: the version is the base.
    manifest_with(|m| m["components"][3]["version"] = json!("2026-12-10")).unwrap();
}

#[test]
fn a_delta_carries_at_most_forty_files() {
    let files = |count: usize| {
        (0..count)
            .map(|day| file(&format!("components/cve_list/{day}.zip")))
            .collect::<Vec<_>>()
    };
    manifest_with(|m| m["components"][3]["files"] = json!(files(40))).unwrap();
    assert!(manifest_with(|m| m["components"][3]["files"] = json!(files(41))).is_err());
    manifest_with(|m| m["components"][3]["files"] = json!([])).unwrap();
}
