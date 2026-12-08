//! The package a feed version publishes, named as Syft names a package (its type and purl), so the
//! SBOM job can put it into the version's SBOM without knowing the ecosystem.

/// One published version. Only a feed whose archive Syft reads without its own package gives one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Published {
    pub name: String,
    pub version: String,
    /// Syft's package type (`artifacts[].type` of `syft-json`).
    pub package_type: &'static str,
    pub purl: String,
}

impl Published {
    /// `pkg:<purl_type>/<name>@<version>`, as Syft 1.57.2 writes it: the name in its own case with
    /// its `/` kept, and the version percent-encoded (`+` is `%2B`).
    pub fn new(purl_type: &str, package_type: &'static str, name: &str, version: &str) -> Self {
        let path: Vec<String> = name.split('/').map(encoded).collect();
        Self {
            name: name.to_owned(),
            version: version.to_owned(),
            package_type,
            purl: format!("pkg:{purl_type}/{}@{}", path.join("/"), encoded(version)),
        }
    }
}

/// Percent-encodes every byte that is not an RFC 3986 unreserved character.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
