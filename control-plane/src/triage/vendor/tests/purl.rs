//! Purls: one canonical form, and only equal identifiers match.

use super::super::purl::Purl;

fn purl(text: &str) -> Purl {
    Purl::parse(text).unwrap_or_else(|| panic!("{text} is a purl"))
}

#[test]
fn a_purl_has_one_canonical_form_that_reads_back() {
    for (text, canonical, base) in [
        (
            "PKG:NPM/%40acme/billing@2.3.1",
            "pkg:npm/%40acme/billing@2.3.1",
            "pkg:npm/%40acme/billing",
        ),
        // A scope that is not encoded is no version.
        (
            "pkg:npm/@acme/billing",
            "pkg:npm/%40acme/billing",
            "pkg:npm/%40acme/billing",
        ),
        (
            "pkg:npm/@acme/billing@2.3.1",
            "pkg:npm/%40acme/billing@2.3.1",
            "pkg:npm/%40acme/billing",
        ),
        (
            "pkg:deb/debian/lib@1:2.0+deb1?distro=debian-12&arch=amd64",
            "pkg:deb/debian/lib@1%3A2.0%2Bdeb1?arch=amd64&distro=debian-12",
            "pkg:deb/debian/lib",
        ),
        (
            "pkg:pypi/Zope.Interface@7.0",
            "pkg:pypi/zope-interface@7.0",
            "pkg:pypi/zope-interface",
        ),
        (
            "pkg:maven/com.acme/app@1?type=jar",
            "pkg:maven/com.acme/app@1",
            "pkg:maven/com.acme/app",
        ),
        (
            "pkg:maven/com.acme/app@1?type=war",
            "pkg:maven/com.acme/app@1?type=war",
            "pkg:maven/com.acme/app",
        ),
        (
            "pkg://golang/github.com/Acme/pay@v2.0.0%2Bincompatible#/cmd/pay/",
            "pkg:golang/github.com/Acme/pay@v2.0.0%2Bincompatible#cmd/pay",
            "pkg:golang/github.com/Acme/pay",
        ),
        (
            "pkg:oci/app?tag=&repository_url=ghcr.io%2Facme%2Fapp",
            "pkg:oci/app?repository_url=ghcr.io/acme/app",
            "pkg:oci/app",
        ),
    ] {
        let read = purl(text);
        assert_eq!(read.to_string(), canonical);
        assert_eq!(purl(canonical), read, "{canonical} reads back");
        assert_eq!(read.base(), base);
    }
    for not in [
        "",
        "pkg",
        "é:npm/lib",
        "npm/lib@1",
        "cpe:2.3:a:acme:lib",
        "pkg:npm",
        "pkg:npm/",
        "pkg:/lib",
        "pkg:npm/lib@",
        "pkg:npm/lib@1?arch",
        "pkg:npm/lib@1?a=1&a=2",
        "pkg:npm/lib@1?=1",
        "pkg:npm/%ff@1",
    ] {
        assert_eq!(Purl::parse(not), None, "{not:?}");
    }
}

#[test]
fn a_vendors_purl_names_only_what_is_equal() {
    let syft = "pkg:deb/debian/lib@1.0?arch=amd64&distro=debian-12";
    let app = "pkg:oci/app@sha256%3Aab?repository_url=ghcr.io/acme/app";
    for (vendor, actual, names) in [
        ("pkg:deb/debian/lib@1.0", syft, true),
        ("pkg:deb/debian/lib", syft, true),
        ("pkg:deb/debian/lib@1.0?arch=amd64", syft, true),
        ("pkg:deb/debian/lib@1.0?arch=arm64", syft, false),
        ("pkg:deb/debian/lib@1.0?epoch=1", syft, false),
        ("pkg:deb/debian/lib@1.0#usr/lib", syft, false),
        ("pkg:deb/debian/lib@1.0.0", syft, false),
        ("pkg:deb/debian/lib@>=1.0", syft, false),
        ("pkg:deb/ubuntu/lib@1.0", syft, false),
        ("pkg:deb/lib@1.0", syft, false),
        ("pkg:rpm/debian/lib@1.0", syft, false),
        ("pkg:npm/Lib@1", "pkg:npm/lib@1", false),
        ("pkg:pypi/Pillow@9.0.0", "pkg:pypi/pillow@9.0.0", true),
        ("pkg:pypi/pillow@9.0.0", "pkg:pypi/Pillow@9.0.0", true),
        ("pkg:maven/a/b@1?type=jar", "pkg:maven/a/b@1", true),
        ("pkg:maven/a/b@1", "pkg:maven/a/b@1?type=jar", true),
        ("pkg:maven/a/b@1?type=pom", "pkg:maven/a/b@1", false),
        // An OCI name alone is on many registries, and a tag is no version of a digest.
        ("pkg:oci/app", app, false),
        ("pkg:oci/app?repository_url=ghcr.io/acme/app", app, true),
        ("pkg:oci/app?repository_url=ghcr.io/evil/app", app, false),
        (
            "pkg:oci/app?tag=1&repository_url=ghcr.io/acme/app",
            app,
            false,
        ),
        (
            "pkg:oci/app@1.0?repository_url=ghcr.io/acme/app",
            app,
            false,
        ),
    ] {
        assert_eq!(
            purl(vendor).names(&purl(actual)),
            names,
            "{vendor} for {actual}"
        );
    }
}
