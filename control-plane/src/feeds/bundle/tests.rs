//! The bundle commands' arguments, and the manifest and scope rules with their caps.

use serde_json::{Value, json};

use super::{
    Command, Create, Error,
    manifest::Manifest,
    parse,
    scope::{PackageQuery, Scope, is_id},
};
use crate::enrichment::osv::Query;

/// What a case is, and how it changes a valid document.
type Change<'a> = (&'a str, &'a dyn Fn(&mut Value));

fn args(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

#[test]
fn each_command_takes_its_own_arguments() {
    assert_eq!(
        parse(&args("create --key k.key --out b.tar")).unwrap(),
        Command::Create(Create {
            key: "k.key".to_owned(),
            scope: None,
            out: Some("b.tar".into()),
        })
    );
    assert_eq!(
        parse(&args("verify --key k.pub b.tar")).unwrap(),
        Command::Verify {
            key: "k.pub".into(),
            bundle: "b.tar".into()
        }
    );
    assert_eq!(parse(&args("scope")).unwrap(), Command::Scope { out: None });
    for refused in [
        "create --scope s.json",
        "create --key a --key b",
        "create --key a extra",
        "verify --key k.pub",
        "verify b.tar",
        "scope --key k",
        "scope --out",
        "import b.tar",
    ] {
        assert!(
            matches!(parse(&args(refused)), Err(Error::Usage(_))),
            "{refused}"
        );
    }
    assert!(matches!(parse(&[]), Err(Error::Usage(_))));
}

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
    let refused: [Change; 20] = [
        ("an unknown field", &|m| m["extra"] = json!(1)),
        ("an unknown component field", &|m| {
            m["components"][0]["extra"] = json!(1)
        }),
        ("format version 2", &|m| m["format_version"] = json!(2)),
        ("another format", &|m| m["format"] = json!("tar")),
        ("an unknown component", &|m| {
            m["components"][1]["name"] = json!("eol")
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
        ("OSV in another mode than the scope's", &|m| {
            m["components"][4]["mode"] = json!("full")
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
    let refused: [Change; 9] = [
        ("an unknown field", &|s| {
            s["host"] = json!("registry.internal")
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
        ("a later version", &|s| s["format_version"] = json!(2)),
    ];
    for (what, change) in refused {
        assert!(scope_with(change).is_err(), "{what}");
    }
}

#[test]
fn a_scope_lists_at_most_250000_ids() {
    let ids = |count: usize| json!(vec!["A"; count]);
    scope_with(|s| s["vulnerability_ids"] = ids(250_000)).unwrap();
    assert!(scope_with(|s| s["vulnerability_ids"] = ids(250_001)).is_err());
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
