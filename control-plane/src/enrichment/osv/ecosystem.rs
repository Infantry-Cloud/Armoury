//! A purl as an OSV package (Stories 4.13 and 4.14): its ecosystem, its name as OSV writes it and its
//! version, and the prefilter keys that `enrichment.osv_package_keys` gives.
//! NOTE: a change of these rules needs a new `RULES` in `scan/osv/follow.rs`.

use percent_encoding::percent_decode_str;

/// Drupal's own repository, where a Composer package of the vendor `drupal` has its other records.
const DRUPAL: &str = "Packagist:https://packages.drupal.org/8";

/// The OSV ecosystems that Armoury evaluates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecosystem {
    Npm,
    PyPi,
    Go,
    CratesIo,
    Maven,
    NuGet,
    RubyGems,
    Packagist,
}

impl Ecosystem {
    /// `name` as this ecosystem compares names: PEP 503 for PyPI, without case for NuGet and Packagist.
    fn normalised(self, name: &str) -> String {
        match self {
            Self::PyPi => collapse(&name.to_lowercase()),
            Self::NuGet | Self::Packagist => name.to_lowercase(),
            _ => name.to_owned(),
        }
    }
}

/// An SBOM package in OSV terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub ecosystem: Ecosystem,
    /// Decoded; an npm scope and a Go module path included, normalised as its ecosystem compares names.
    pub name: String,
    pub version: String,
}

impl Package {
    /// Each `affected[].package.ecosystem` that names this package's ecosystem.
    fn osv_ecosystems(&self) -> &'static [&'static str] {
        match self.ecosystem {
            Ecosystem::Npm => &["npm"],
            Ecosystem::PyPi => &["PyPI"],
            Ecosystem::Go => &["Go"],
            Ecosystem::CratesIo => &["crates.io"],
            Ecosystem::Maven => &["Maven"],
            Ecosystem::NuGet => &["NuGet"],
            Ecosystem::RubyGems => &["RubyGems"],
            Ecosystem::Packagist if self.name.starts_with("drupal/") => &["Packagist", DRUPAL],
            Ecosystem::Packagist => &["Packagist"],
        }
    }

    /// True when an `affected[].package` of `ecosystem` and `name` is this package.
    pub fn is(&self, ecosystem: &str, name: &str) -> bool {
        self.osv_ecosystems().contains(&ecosystem) && self.ecosystem.normalised(name) == self.name
    }

    /// The prefilter keys, as `enrichment.osv_package_keys` writes them.
    pub fn keys(&self) -> Vec<String> {
        let name = collapse(&self.name.to_lowercase());
        self.osv_ecosystems()
            .iter()
            .map(|ecosystem| format!("{}:{name}", ecosystem.to_lowercase()))
            .collect()
    }
}

/// The package of `purl`; None for another purl type, a purl without a version or one that does not decode.
pub fn package(purl: &str) -> Option<Package> {
    let purl = purl.split_once('#').map_or(purl, |(path, _)| path);
    let purl = purl.split_once('?').map_or(purl, |(path, _)| path);
    let (scheme, rest) = (purl.get(..4)?, purl.get(4..)?);
    if !scheme.eq_ignore_ascii_case("pkg:") {
        return None;
    }
    let (kind, rest) = rest.split_once('/')?;
    let (coordinates, version) = rest.rsplit_once('@')?;
    let segments = coordinates
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(decode)
        .collect::<Option<Vec<_>>>()?;
    let (name, namespace) = segments.split_last()?;
    let joined = |separator: &str| {
        namespace
            .iter()
            .chain(std::iter::once(name))
            .cloned()
            .collect::<Vec<_>>()
            .join(separator)
    };
    let (ecosystem, name) = match kind.to_ascii_lowercase().as_str() {
        "npm" => (Ecosystem::Npm, joined("/")),
        "pypi" => (Ecosystem::PyPi, name.clone()),
        "golang" => (Ecosystem::Go, joined("/")),
        "cargo" => (Ecosystem::CratesIo, name.clone()),
        "maven" => (Ecosystem::Maven, joined(":")),
        "nuget" => (Ecosystem::NuGet, name.clone()),
        "gem" => (Ecosystem::RubyGems, name.clone()),
        "composer" => (Ecosystem::Packagist, joined("/")),
        _ => return None,
    };
    let version = decode(version)?;
    (!version.is_empty()).then_some(Package {
        ecosystem,
        name: ecosystem.normalised(&name),
        version,
    })
}

fn decode(text: &str) -> Option<String> {
    percent_decode_str(text)
        .decode_utf8()
        .ok()
        .map(|text| text.into_owned())
}

/// Each run of `-`, `_` and `.` as one `-` (the prefilter's `[-_.]+`).
fn collapse(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_run = false;
    for character in text.chars() {
        let separator = matches!(character, '-' | '_' | '.');
        if !separator {
            collapsed.push(character);
        } else if !in_run {
            collapsed.push('-');
        }
        in_run = separator;
    }
    collapsed
}
