//! Package URLs of vendors and of the inventory in one canonical form, so that only equal identifiers match.

use std::{collections::BTreeMap, fmt};

use percent_encoding::percent_decode_str;

use crate::inventory::{encoded_path, purl, pypi_name};

/// A parsed purl, percent-decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purl {
    kind: String,
    /// The namespace and the name, with their `/`.
    path: String,
    version: Option<String>,
    qualifiers: BTreeMap<String, String>,
    subpath: Option<String>,
}

impl Purl {
    /// None for text that is not a purl, or one that says a part twice or leaves it empty.
    pub fn parse(text: &str) -> Option<Self> {
        let scheme = text.get(..4)?;
        if !scheme.eq_ignore_ascii_case("pkg:") {
            return None;
        }
        let rest = text.get(4..)?.trim_start_matches('/');
        let (rest, subpath) = match rest.rsplit_once('#') {
            Some((rest, subpath)) => (rest, Some(decoded(subpath.trim_matches('/'))?)),
            None => (rest, None),
        };
        let (rest, qualifiers) = match rest.split_once('?') {
            Some((rest, qualifiers)) => (rest, parse_qualifiers(qualifiers)?),
            None => (rest, BTreeMap::new()),
        };
        let (kind, rest) = rest.split_once('/')?;
        let kind = kind.to_ascii_lowercase();
        // An `@` before a `/` is the scope of an npm name, not a version.
        let (path, version) = match rest.rsplit_once('@') {
            Some((path, version)) if !version.contains('/') => (path, Some(decoded(version)?)),
            _ => (rest, None),
        };
        let mut path = decoded(path.trim_matches('/'))?;
        if kind == "pypi" {
            path = pypi_name(&path);
        }
        let mut purl = Self {
            kind,
            path,
            version,
            qualifiers,
            subpath: subpath.filter(|subpath| !subpath.is_empty()),
        };
        // An empty version is no version that a vendor could mean; it must not become "every version".
        if purl.kind.is_empty() || purl.path.is_empty() || purl.version.as_deref() == Some("") {
            return None;
        }
        // The default packaging of Maven, which Syft leaves out.
        if purl.kind == "maven"
            && purl
                .qualifiers
                .get("type")
                .is_some_and(|kind| kind == "jar")
        {
            purl.qualifiers.remove("type");
        }
        Some(purl)
    }

    pub fn has_version(&self) -> bool {
        self.version.is_some()
    }

    /// The same package in `version`.
    pub fn in_version(&self, version: &str) -> Self {
        Self {
            version: Some(version.to_owned()),
            ..self.clone()
        }
    }

    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    pub fn is_oci(&self) -> bool {
        self.kind == "oci"
    }

    /// Without version, qualifiers and subpath, as the SQL function `inventory.purl_base` gives it.
    pub fn base(&self) -> String {
        purl(&self.kind, &self.path, "")
    }

    /// Whether the package `actual` is the one that this purl of a vendor names: each part that the
    /// vendor gives is equal, and one that it leaves out matches any.
    pub fn names(&self, actual: &Self) -> bool {
        // A repository name alone is on many registries.
        if self.is_oci() && !self.has_version() && !self.qualifiers.contains_key("repository_url") {
            return false;
        }
        self.kind == actual.kind
            && self.path == actual.path
            && (self.version.is_none() || self.version == actual.version)
            && (self.subpath.is_none() || self.subpath == actual.subpath)
            && self
                .qualifiers
                .iter()
                .all(|(key, value)| actual.qualifiers.get(key) == Some(value))
    }
}

/// The canonical text, which `parse` reads back.
impl fmt::Display for Purl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let version = self.version.as_deref().unwrap_or_default();
        formatter.write_str(&purl(&self.kind, &self.path, version))?;
        for (at, (key, value)) in self.qualifiers.iter().enumerate() {
            let mark = if at == 0 { '?' } else { '&' };
            write!(formatter, "{mark}{key}={}", encoded_path(value))?;
        }
        if let Some(subpath) = &self.subpath {
            write!(formatter, "#{}", encoded_path(subpath))?;
        }
        Ok(())
    }
}

/// A qualifier without a value is none; a repeated key says two things.
fn parse_qualifiers(text: &str) -> Option<BTreeMap<String, String>> {
    let mut qualifiers = BTreeMap::new();
    for pair in text.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=')?;
        let key = key.to_ascii_lowercase();
        let valid = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
        if key.is_empty() || !key.bytes().all(valid) {
            return None;
        }
        let value = decoded(value)?;
        if !value.is_empty() && qualifiers.insert(key, value).is_some() {
            return None;
        }
    }
    Some(qualifiers)
}

fn decoded(text: &str) -> Option<String> {
    percent_decode_str(text)
        .decode_utf8()
        .ok()
        .map(|text| text.into_owned())
}
