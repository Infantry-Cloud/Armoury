//! Unit tests of the match keys: the names Grype matches on, Root.io variants, cut keys and CPEs.

use super::*;

fn keys(name: &str, purl: Option<&str>, cpes: &[&str]) -> Vec<String> {
    let cpes: Vec<String> = cpes.iter().map(|cpe| (*cpe).to_owned()).collect();
    let mut keys = BTreeSet::new();
    package_keys(name, purl, &cpes, &[], &mut keys);
    keys.into_iter().collect()
}

#[test]
fn keys_cover_the_names_grype_matches_on() {
    assert_eq!(match_key("Foo__Bar.baz-Qux"), "foo-bar-baz-qux");
    // A Java package: Grype's diff names it `group:artifact`.
    let java = keys(
        "log4j-core",
        Some("pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1"),
        &["cpe:2.3:a:apache:log4j:2.14.1:*:*:*:*:*:*:*"],
    );
    assert!(
        java.contains(&match_key("org.apache.logging.log4j:log4j-core")),
        "{java:?}"
    );
    assert!(
        java.contains(&"log4j".to_owned()),
        "the CPE product: {java:?}"
    );
    // A scoped npm package, URL-decoded.
    let npm = keys("@babel/core", Some("pkg:npm/%40babel/core@7.0.0"), &[]);
    assert!(npm.contains(&"@babel/core".to_owned()), "{npm:?}");
    // A Go module path.
    let go = keys(
        "google.golang.org/grpc",
        Some("pkg:golang/google.golang.org/grpc@v1.58.2"),
        &[],
    );
    assert_eq!(
        go,
        ["google-golang-org/grpc", "google-golang-org:grpc", "grpc"]
    );
    // OS packages match on their source package.
    let deb = keys(
        "libssl3",
        Some(
            "pkg:deb/debian/libssl3@3.0.11-1~deb12u2?arch=amd64&upstream=openssl&distro=debian-12",
        ),
        &[],
    );
    assert!(deb.contains(&"openssl".to_owned()), "{deb:?}");
    let deb_versioned = keys(
        "libc6",
        Some("pkg:deb/debian/libc6@2.36-9?upstream=glibc%402.36-9"),
        &[],
    );
    assert!(
        deb_versioned.contains(&"glibc".to_owned()),
        "{deb_versioned:?}"
    );
    let rpm = keys(
        "openssl-libs",
        Some(
            "pkg:rpm/redhat/openssl-libs@3.0.7-25.el9?arch=x86_64&upstream=openssl-3.0.7-25.el9.src.rpm",
        ),
        &[],
    );
    assert!(rpm.contains(&"openssl".to_owned()), "{rpm:?}");
    // PyPI names normalise like PEP 503.
    assert!(keys("Pillow", None, &[]).contains(&match_key("pillow")));
    assert_eq!(
        keys("zope.interface", None, &[]),
        [match_key("zope_interface")]
    );
}

#[test]
fn root_io_names_also_match_without_their_prefix_and_long_keys_are_cut() {
    let keys = |name: &str| match_keys(name).collect::<Vec<_>>();
    assert_eq!(keys("rootio-openssl"), ["rootio-openssl", "openssl"]);
    assert_eq!(keys("rootio_requests"), ["rootio-requests", "requests"]);
    assert_eq!(
        keys("io.root.org.apache:log4j-core"),
        ["io-root-org-apache:log4j-core", "org-apache:log4j-core"]
    );
    assert_eq!(
        keys("@rootio/babel__core"),
        ["@rootio/babel-core", "@babel/core"]
    );
    assert_eq!(keys("openssl"), ["openssl"]);
    let long = "é".repeat(1500);
    assert_eq!(match_key(&long).len(), 2000, "cut at a character boundary");
    assert_eq!(
        match_key(&long),
        match_key(&format!("{long}x")),
        "both sides cut alike"
    );
}

#[test]
fn a_cpe_product_is_unescaped_and_never_a_wildcard() {
    assert_eq!(
        cpe_product(r"cpe:2.3:a:nodejs:node\.js:18.0.0:*:*:*:*:*:*:*").as_deref(),
        Some("node.js")
    );
    assert_eq!(cpe_product("cpe:2.3:a:vendor:*:1:*:*:*:*:*:*:*"), None);
    assert_eq!(cpe_product("not a cpe"), None);
}
