//! The fixture fleet of the equivalence test: one package per matcher kind, each with the names
//! Grype 0.122.1 matches it on, stated by hand.

use super::Package;

pub(super) const fn package(
    name: &'static str,
    purl: Option<&'static str>,
    grype: &'static [(&'static str, &'static str)],
) -> Package {
    Package {
        name,
        purl,
        cpes: &[],
        java: &[],
        grype,
    }
}

pub(super) fn fleet() -> Vec<(&'static str, Package)> {
    vec![
        (
            "deb",
            package(
                "libssl3",
                Some(
                    "pkg:deb/debian/libssl3@3.0.11-1?arch=amd64&upstream=openssl&distro=debian-12",
                ),
                &[("deb", "libssl3"), ("deb", "openssl")],
            ),
        ),
        (
            "rpm",
            package(
                "openssl-libs",
                Some(
                    "pkg:rpm/redhat/openssl-libs@3.0.7-25.el9?arch=x86_64&upstream=openssl-3.0.7-25.el9.src.rpm",
                ),
                &[("rpm", "openssl-libs"), ("rpm", "openssl")],
            ),
        ),
        (
            "java",
            package(
                "log4j-core",
                Some("pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1"),
                &[("java-archive", "org.apache.logging.log4j:log4j-core")],
            ),
        ),
        // Syft guessed the purl group; Grype also matches the pom group with the artifact and the
        // manifest Name.
        (
            "java metadata",
            Package {
                java: &[
                    "org.springframework:spring-core",
                    "org.springframework:Spring Core",
                ],
                ..package(
                    "spring-core",
                    Some("pkg:maven/spring-core/spring-core@5.3.0"),
                    &[
                        ("java-archive", "spring-core:spring-core"),
                        ("java-archive", "org.springframework:spring-core"),
                        ("java-archive", "org.springframework:Spring Core"),
                    ],
                )
            },
        ),
        (
            "npm",
            package(
                "@babel/core",
                Some("pkg:npm/%40babel/core@7.0.0"),
                &[("npm", "@babel/core")],
            ),
        ),
        (
            "go",
            package(
                "google.golang.org/grpc",
                Some("pkg:golang/google.golang.org/grpc@v1.58.2"),
                &[("go-module", "google.golang.org/grpc")],
            ),
        ),
        (
            "python",
            package(
                "Pillow",
                Some("pkg:pypi/Pillow@9.0.0"),
                &[("python", "pillow")],
            ),
        ),
        (
            "binary",
            Package {
                cpes: &["cpe:2.3:a:nodejs:node\\.js:18.0.0:*:*:*:*:*:*:*"],
                ..package("node", None, &[("cpe", "node.js")])
            },
        ),
        // A Root.io package (version `-root.io.`): Grype also matches the prefixed name.
        (
            "root.io",
            package(
                "curl",
                Some("pkg:apk/alpine/curl@8.5.0-r0-root.io.1"),
                &[("apk", "curl"), ("apk", "rootio-curl")],
            ),
        ),
        (
            "unaffected",
            package(
                "zlib1g",
                Some("pkg:deb/debian/zlib1g@1.2.13?upstream=zlib"),
                &[("deb", "zlib1g"), ("deb", "zlib")],
            ),
        ),
    ]
}
