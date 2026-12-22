//! Unit tests of the four version orders of Story 4.14: one ordered list for each ecosystem, checked
//! pair by pair against its reference implementation, and the texts that do not parse.

use std::cmp::Ordering;

use super::Order;

/// Each entry holds equal versions; every entry is before the next one and all later ones.
fn assert_ordered(order: Order, ascending: &[&[&str]]) {
    let placed: Vec<(usize, &str)> = ascending
        .iter()
        .enumerate()
        .flat_map(|(place, equal)| equal.iter().map(move |text| (place, *text)))
        .collect();
    for (left_place, left) in &placed {
        for (right_place, right) in &placed {
            let found = order
                .parse(left)
                .unwrap()
                .partial_cmp(&order.parse(right).unwrap());
            assert_eq!(
                found,
                Some(left_place.cmp(right_place)),
                "{left} against {right}"
            );
        }
    }
}

fn assert_unparsed(order: Order, texts: &[&str]) {
    for text in texts {
        assert_eq!(order.parse(text), None, "{text:?}");
    }
}

#[test]
fn maven_orders_as_comparable_version() {
    assert_ordered(
        Order::Maven,
        &[
            &["1-alpha-1", "1.0-a1", "1.0.0-ALPHA1"],
            &["1-beta-2", "1.0b2"],
            &["1-milestone-1", "1.0-m1", "1.0.M1"],
            &["1-rc-1", "1.0-cr1", "1.0.RC1"],
            &["1-SNAPSHOT", "1.0-snapshot"],
            &["1", "1.0", "1.0.0", "1.0.Final", "1-ga", "1.0.RELEASE"],
            &["1-sp", "1.0-sp"],
            &["1-jre", "1.0.jre"],
            &["1-1"],
            &["1.0.1"],
            &["1.2", "1.02"],
            &["1.10"],
            &["1.999999999999"],
            &["1.99999999999999999999999"],
            &["2.0-rc1"],
            &["2"],
        ],
    );
    assert_unparsed(
        Order::Maven,
        &[
            "",
            "latest",
            "${revision}",
            "Finchley.SR1",
            "v1.0",
            "1.\u{661}",
        ],
    );
}

#[test]
fn maven_order_is_not_total_as_in_the_reference() {
    let parse = |text| Order::Maven.parse(text).unwrap();
    assert!(parse("1-0-alpha") > parse("1-foo"));
    assert!(parse("1-foo") > parse("1"));
    assert!(parse("1") > parse("1-0-alpha"));
}

#[test]
fn nuget_orders_as_nuget_version() {
    assert_ordered(
        Order::NuGet,
        &[
            &["1.0.0--1"],
            &["1.0.0-1"],
            &["1.0.0-2"],
            // Past 32 bits a label is text, and text compares by character.
            &["1.0.0-10000000000"],
            &["1.0.0-9999999999"],
            &["1.0.0-alpha", "1.0-ALPHA", "1-Alpha+build"],
            &["1.0.0-alpha.1"],
            &["1.0.0-alpha.beta"],
            &["1.0.0-rc10"],
            &["1.0.0-rc2"],
            &["1", "1.0", "1.0.0", "1.0.0.0", "1.0.0+build.7", "01.0"],
            &["1.0.0.1"],
            &["1.2.3.4"],
            &["1.2.3.5-beta"],
            &["1.2.3.5"],
            &["1.10"],
        ],
    );
    assert_unparsed(
        Order::NuGet,
        &[
            "",
            "1.2.3.4.5",
            "v1.0",
            "1..0",
            "1.0-",
            "1.0-a..b",
            "1.0-01",
            "1.0+",
            "1.0-a_b",
            "+1.0",
            "1.-1",
            "4294967296.0",
            "latest",
        ],
    );
}

#[test]
fn rubygems_orders_as_gem_version() {
    assert_ordered(
        Order::RubyGems,
        &[
            &["1.0.0.RC1"],
            &["1.0.a", "1.a", "1.0.0.a.0"],
            &["1.0.0.a1", "1.0.a.1"],
            &["1.0.0.beta2"],
            &["1.0.0.beta10"],
            &["1.0.0.rc1", "1.0.rc.1"],
            &["1", "1.0", "1.0.0", "01.0"],
            &["1.0.1"],
            &["1.2"],
            &["1.10"],
            &["1.99999999999999999999999"],
            &["2.0.pre"],
            &["2"],
        ],
    );
    assert_unparsed(
        Order::RubyGems,
        &[
            "",
            "1.0.0-java",
            "1.13.10-x86_64-linux",
            "a.1",
            "1a",
            "1..0",
            "1.0.",
            "1.0_1",
            "v1.0",
        ],
    );
}

#[test]
fn packagist_orders_as_composer_and_version_compare() {
    assert_ordered(
        Order::Packagist,
        &[
            &["1.0.0-dev", "1.0--dev", "1.0_dev"],
            &["1.0.0-alpha", "v1.0-a", "1.0.0ALPHA"],
            &["1.0.0-alpha1", "1.0a1", "1.0-alpha.1"],
            &["1.0.0-beta-dev"],
            &["1.0.0-beta", "1.0b"],
            &["1.0.0-beta2-dev"],
            &["1.0.0-beta2", "V1.0.0.beta-2"],
            &["1.0.0-beta2.1"],
            &["1.0.0-beta10"],
            &["1.0.0-RC1", "1.0rc1"],
            &[
                "1",
                "1.0",
                "v1.0.0.0",
                "1.0+build",
                "1.0-stable",
                "1.0.",
                "1.0-stable-dev",
            ],
            &["1.0.0-patch-dev"],
            &["1.0.0-pl", "1.0p"],
            &["1.0.0-patch1", "1.0-p1"],
            &["1.0.0.1"],
            &["1.2"],
            &["1.10"],
            &["1.99999999999999999998", "1.99999999999999999999"],
            &["2023.01.01"],
        ],
    );
    assert_unparsed(
        Order::Packagist,
        &[
            "",
            "dev-main",
            "1.x-dev",
            "1.0.x-dev",
            "20230101",
            "2023-01-01",
            "1.2.3.4.5",
            "1.0--",
            "1.0+",
            "1.0-foo",
            "1.0-beta.",
            "1.0-Stable",
            "latest",
        ],
    );
}

#[test]
fn a_hostile_text_neither_panics_nor_recurses() {
    for part in [
        "-", ".", "1-", "1.a", "a1", "0.", "-a", ".-", "\u{661}", "9", "+",
    ] {
        let text = format!("1{}", part.repeat(200_000));
        for order in [
            Order::Maven,
            Order::NuGet,
            Order::RubyGems,
            Order::Packagist,
        ] {
            if let Some(version) = order.parse(&text) {
                assert_eq!(version.partial_cmp(&version.clone()), Some(Ordering::Equal));
            }
        }
    }
}
