//! Unit tests of the OSV event rules and of each ecosystem's purl mapping and version order.

use serde_json::{Value, json};

use super::{Verdict, verdict};
use crate::enrichment::osv::ecosystem::{Ecosystem, Order, package};

fn range(kind: &str, events: Value) -> Value {
    json!({ "type": kind, "events": events })
}

fn below_101() -> Value {
    range(
        "SEMVER",
        json!([{ "introduced": "0" }, { "fixed": "1.0.1" }]),
    )
}

#[test]
fn a_range_holds_a_version_by_the_osv_event_rules() {
    let two_spans = range(
        "SEMVER",
        json!([{ "introduced": "2.0.0" }, { "fixed": "2.0.5" }, { "introduced": "0" }, { "fixed": "1.0.1" }]),
    );
    let holds = |version: &str, range: &Value| verdict(Ecosystem::Npm, version, range);
    assert_eq!(
        holds("1.0.0", &two_spans),
        Verdict::Holds(vec!["1.0.1".to_owned(), "2.0.5".to_owned()])
    );
    assert_eq!(holds("1.0.1", &two_spans), Verdict::Clear);
    assert_eq!(holds("1.5.0", &two_spans), Verdict::Clear);
    assert_eq!(
        holds("2.0.1", &two_spans),
        Verdict::Holds(vec!["2.0.5".to_owned()])
    );
    assert_eq!(holds("2.1.0", &two_spans), Verdict::Clear);
    let last = range(
        "SEMVER",
        json!([{ "introduced": "1.0.0" }, { "last_affected": "1.2.0" }]),
    );
    assert_eq!(holds("1.2.0", &last), Verdict::Holds(vec![]));
    assert_eq!(holds("1.2.1", &last), Verdict::Clear);
    assert_eq!(holds("0.9.0", &last), Verdict::Clear);
    let limited = range(
        "SEMVER",
        json!([{ "introduced": "0" }, { "limit": "3.0.0" }]),
    );
    assert_eq!(holds("2.9.9", &limited), Verdict::Holds(vec![]));
    assert_eq!(holds("3.0.0", &limited), Verdict::Clear);
    let two_limits = range(
        "SEMVER",
        json!([{ "introduced": "0" }, { "limit": "2.0.0" }, { "limit": "4.0.0" }]),
    );
    assert_eq!(holds("3.0.0", &two_limits), Verdict::Holds(vec![]));
    assert_eq!(holds("4.0.0", &two_limits), Verdict::Clear);
    let open = range("SEMVER", json!([{ "introduced": "0" }, { "limit": "*" }]));
    assert_eq!(holds("9.0.0", &open), Verdict::Holds(vec![]));
    // A prerelease is before its release; build metadata does not count (SemVer precedence).
    assert_eq!(
        holds("1.0.1-rc.1", &below_101()),
        Verdict::Holds(vec!["1.0.1".to_owned()])
    );
    assert_eq!(holds("1.0.1+build.7", &below_101()), Verdict::Clear);
}

#[test]
fn each_ecosystem_maps_its_purl_and_orders_its_versions() {
    let scoped = package("pkg:npm/%40acme/lib@1.0.0?arch=x#sub").unwrap();
    assert_eq!(
        (
            scoped.ecosystem,
            scoped.name.as_str(),
            scoped.version.as_str()
        ),
        (Ecosystem::Npm, "@acme/lib", "1.0.0")
    );
    assert_eq!(scoped.key(), "npm:@acme/lib");
    let python = package("pkg:pypi/Zope.Interface@5.0").unwrap();
    assert_eq!(
        (python.ecosystem, python.name.as_str()),
        (Ecosystem::PyPi, "zope-interface")
    );
    assert!(Ecosystem::PyPi.same_name("zope_interface", &python.name));
    assert_eq!(python.key(), "pypi:zope-interface");
    let go = package("pkg:golang/github.com/foo/bar@v1.2.3").unwrap();
    assert_eq!(
        (go.ecosystem, go.name.as_str(), go.version.as_str()),
        (Ecosystem::Go, "github.com/foo/bar", "v1.2.3")
    );
    assert_eq!(go.key(), "go:github-com/foo/bar");
    let crate_ = package("pkg:cargo/serde_json@1.0.0").unwrap();
    assert_eq!(
        (crate_.ecosystem, crate_.key().as_str()),
        (Ecosystem::CratesIo, "crates.io:serde-json")
    );
    let maven = package("pkg:maven/org.acme/lib@1.0").unwrap();
    assert_eq!(
        (maven.ecosystem, maven.name.as_str()),
        (Ecosystem::Counted("Maven"), "org.acme:lib")
    );
    for none in [
        "pkg:deb/debian/libc@2.36",
        "pkg:npm/lib",
        "pkg:npm/b%ffad@1",
        "npm/lib@1",
    ] {
        assert_eq!(package(none), None, "{none}");
    }
    // Go drops its `v`; PyPI orders by PEP 440, where a SemVer parse would fail or misorder.
    let go_range = range(
        "ECOSYSTEM",
        json!([{ "introduced": "0" }, { "fixed": "1.2.4" }]),
    );
    assert_eq!(
        verdict(Ecosystem::Go, "v1.2.3", &go_range),
        Verdict::Holds(vec!["1.2.4".to_owned()])
    );
    let pep = Order::of("ECOSYSTEM", Ecosystem::PyPi).unwrap();
    assert!(pep.parse("1.0rc1") < pep.parse("1.0") && pep.parse("1.0") < pep.parse("1.0.post1"));
    let py_range = range(
        "ECOSYSTEM",
        json!([{ "introduced": "0" }, { "fixed": "2.0" }]),
    );
    assert_eq!(
        verdict(Ecosystem::PyPi, "2.0rc1", &py_range),
        Verdict::Holds(vec!["2.0".to_owned()])
    );
    assert_eq!(
        verdict(Ecosystem::PyPi, "2.0.post1", &py_range),
        Verdict::Clear
    );
    assert_eq!(
        verdict(Ecosystem::CratesIo, "0.9.9", &below_101()),
        Verdict::Holds(vec!["1.0.1".to_owned()])
    );
}

#[test]
fn a_git_range_and_an_unparsed_version_or_bound_are_not_evaluated() {
    let git = range("GIT", json!([{ "introduced": "abc" }, { "fixed": "def" }]));
    assert_eq!(
        verdict(Ecosystem::Npm, "1.0.0", &git),
        Verdict::NotEvaluated
    );
    assert_eq!(
        verdict(Ecosystem::Npm, "latest", &below_101()),
        Verdict::NotEvaluated
    );
    let bad_bound = range("SEMVER", json!([{ "introduced": "0" }, { "fixed": "1.0" }]));
    assert_eq!(
        verdict(Ecosystem::Npm, "0.5.0", &bad_bound),
        Verdict::NotEvaluated
    );
}
