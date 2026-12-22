//! Unit tests of the OSV event rules, of each ecosystem's purl mapping and of a range in its order.

use serde_json::{Value, json};

use super::{Verdict, verdict};
use crate::enrichment::osv::{
    ecosystem::{Ecosystem, package},
    order::Order,
};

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
        Verdict::Holds(vec!["2.0.5".to_owned(), "1.0.1".to_owned()])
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
    assert_eq!(scoped.keys(), ["npm:@acme/lib"]);
    let python = package("pkg:pypi/Zope.Interface@5.0").unwrap();
    assert_eq!(
        (python.ecosystem, python.name.as_str()),
        (Ecosystem::PyPi, "zope-interface")
    );
    assert!(python.is("PyPI", "zope_interface"));
    assert_eq!(python.keys(), ["pypi:zope-interface"]);
    let go = package("pkg:golang/github.com/foo/bar@v1.2.3").unwrap();
    assert_eq!(
        (go.ecosystem, go.name.as_str(), go.version.as_str()),
        (Ecosystem::Go, "github.com/foo/bar", "v1.2.3")
    );
    assert_eq!(go.keys(), ["go:github-com/foo/bar"]);
    let crate_ = package("pkg:cargo/serde_json@1.0.0").unwrap();
    assert_eq!(
        (crate_.ecosystem, crate_.keys()),
        (Ecosystem::CratesIo, vec!["crates.io:serde-json".to_owned()])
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
fn maven_nuget_rubygems_and_packagist_purls_map_to_their_osv_names() {
    let maven = package("pkg:maven/org.acme/Core_x@1.0?type=jar").unwrap();
    assert_eq!(
        (maven.ecosystem, maven.name.as_str()),
        (Ecosystem::Maven, "org.acme:Core_x")
    );
    assert_eq!(maven.keys(), ["maven:org-acme:core-x"]);
    assert!(maven.is("Maven", "org.acme:Core_x") && !maven.is("Maven", "org.acme:core_x"));
    assert!(!maven.is("Maven:https://repo.example/m2", "org.acme:Core_x"));

    let nuget = package("pkg:nuget/Acme.Lib@1.2.3.4").unwrap();
    assert_eq!(nuget.keys(), ["nuget:acme-lib"]);
    assert!(nuget.is("NuGet", "acme.lib") && nuget.is("NuGet", "Acme.Lib"));
    assert!(!nuget.is("NuGet", "Acme-Lib") && !nuget.is("npm", "acme.lib"));

    let gem = package("pkg:gem/active_lib@1.0.0?platform=java").unwrap();
    assert_eq!(gem.keys(), ["rubygems:active-lib"]);
    assert!(gem.is("RubyGems", "active_lib") && !gem.is("RubyGems", "Active_Lib"));

    let composer = package("pkg:composer/Acme/Lib@v1.0.0").unwrap();
    assert_eq!(composer.keys(), ["packagist:acme/lib"]);
    assert!(composer.is("Packagist", "acme/lib") && composer.is("Packagist", "Acme/lib"));
    let drupal_org = "Packagist:https://packages.drupal.org/8";
    assert!(!composer.is(drupal_org, "acme/lib"));
    let drupal = package("pkg:composer/drupal/webform@5.10.0").unwrap();
    assert_eq!(
        drupal.keys(),
        [
            "packagist:drupal/webform",
            "packagist:https://packages.drupal.org/8:drupal/webform"
        ]
    );
    assert!(drupal.is(drupal_org, "drupal/webform") && drupal.is("Packagist", "drupal/webform"));
}

#[test]
fn a_range_of_each_new_ecosystem_holds_a_version_by_its_order() {
    // (ecosystem, the fixed bound, a version it holds, one it does not, versions that do not parse)
    let cases: [(Ecosystem, &str, &str, &str, &[&str]); 4] = [
        (
            Ecosystem::Maven,
            "2.0",
            "2.0-rc1",
            "2.0.Final",
            &["latest", "${revision}", "Finchley.SR1"],
        ),
        (
            Ecosystem::NuGet,
            "1.2.3.5",
            "1.2.3.4",
            "1.2.3.5+build",
            &["1.2.3.4.5"],
        ),
        (
            Ecosystem::RubyGems,
            "1.0.0",
            "1.0.0.rc1",
            "1.0",
            &["1.0.0-java"],
        ),
        (
            Ecosystem::Packagist,
            "1.0.0",
            "v1.0.0-beta1",
            "1.0",
            &["dev-main", "1.x-dev", "20230101"],
        ),
    ];
    for (ecosystem, fixed, held, clear, unparsed) in cases {
        for kind in ["ECOSYSTEM", "SEMVER"] {
            let range = range(kind, json!([{ "introduced": "0" }, { "fixed": fixed }]));
            assert_eq!(
                verdict(ecosystem, held, &range),
                Verdict::Holds(vec![fixed.to_owned()]),
                "{held}"
            );
            assert_eq!(verdict(ecosystem, clear, &range), Verdict::Clear, "{clear}");
            for version in unparsed {
                assert_eq!(
                    verdict(ecosystem, version, &range),
                    Verdict::NotEvaluated,
                    "{version}"
                );
            }
        }
        let bad_bound = range(
            "ECOSYSTEM",
            json!([{ "introduced": "0" }, { "fixed": unparsed[0] }]),
        );
        assert_eq!(
            verdict(ecosystem, held, &bad_bound),
            Verdict::NotEvaluated,
            "{ecosystem:?}"
        );
    }
}

#[test]
fn bounds_that_maven_orders_in_a_circle_are_evaluated_without_a_sort() {
    // `1-0-alpha` > `1-foo` > `1` > `1-0-alpha`: std's sort may panic on such an order.
    let circle = ["1-0-alpha", "1-foo", "1"];
    let events: Vec<Value> = (0..60)
        .map(|at| match at % 2 {
            0 => json!({ "introduced": circle[at % 3] }),
            _ => json!({ "fixed": circle[at % 3] }),
        })
        .collect();
    for version in circle {
        let verdict = verdict(
            Ecosystem::Maven,
            version,
            &range("ECOSYSTEM", json!(events)),
        );
        assert_ne!(verdict, Verdict::NotEvaluated, "{version}");
    }
    // A tie takes the later event.
    let tie = |events: Value| verdict(Ecosystem::Maven, "1.0", &range("ECOSYSTEM", events));
    assert_eq!(
        tie(json!([{ "introduced": "1" }, { "fixed": "1.0" }])),
        Verdict::Clear
    );
    assert_eq!(
        tie(json!([{ "fixed": "1.0" }, { "introduced": "1" }])),
        Verdict::Holds(vec![])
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
