//! A purl as an OSV package (Story 4.13): its ecosystem, its name as OSV writes it and its version;
//! the prefilter key that `enrichment.osv_package_keys` gives; and the version order of each ecosystem.

use percent_encoding::percent_decode_str;

/// The OSV ecosystems v1 evaluates, and those whose candidates it only counts as not evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecosystem {
    Npm,
    PyPi,
    Go,
    CratesIo,
    /// Maven, NuGet, RubyGems or Packagist, by its OSV name: counted, never evaluated in v1.
    Counted(&'static str),
}

impl Ecosystem {
    /// The `affected[].package.ecosystem` that names this ecosystem.
    pub fn osv_name(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::PyPi => "PyPI",
            Self::Go => "Go",
            Self::CratesIo => "crates.io",
            Self::Counted(name) => name,
        }
    }

    /// True when `osv_name` is the package's name by this ecosystem's rule (PEP 503 for PyPI).
    pub fn same_name(self, osv_name: &str, name: &str) -> bool {
        match self {
            Self::PyPi => pep503(osv_name) == name,
            _ => osv_name == name,
        }
    }
}

/// An SBOM package in OSV terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub ecosystem: Ecosystem,
    /// Decoded; an npm scope and a Go module path included, a PyPI name PEP 503-normalised.
    pub name: String,
    pub version: String,
}

impl Package {
    /// The prefilter key, as `enrichment.osv_package_keys` writes it.
    pub fn key(&self) -> String {
        format!(
            "{}:{}",
            self.ecosystem.osv_name().to_lowercase(),
            collapse(&self.name.to_lowercase())
        )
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
        "pypi" => (Ecosystem::PyPi, pep503(name)),
        "golang" => (Ecosystem::Go, joined("/")),
        "cargo" => (Ecosystem::CratesIo, name.clone()),
        "maven" => (Ecosystem::Counted("Maven"), joined(":")),
        "nuget" => (Ecosystem::Counted("NuGet"), name.clone()),
        "gem" => (Ecosystem::Counted("RubyGems"), name.clone()),
        "composer" => (Ecosystem::Counted("Packagist"), joined("/")),
        _ => return None,
    };
    let version = decode(version)?;
    (!version.is_empty()).then_some(Package {
        ecosystem,
        name,
        version,
    })
}

fn decode(text: &str) -> Option<String> {
    percent_decode_str(text)
        .decode_utf8()
        .ok()
        .map(|text| text.into_owned())
}

/// PEP 503: lower case, each run of `-`, `_` and `.` as one `-`.
fn pep503(name: &str) -> String {
    collapse(&name.to_lowercase())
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

/// A version in one order; two versions compare only within the same order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Version {
    Semver(semver::Version),
    Pep440(pep440_rs::Version),
}

/// The order of a range: SemVer 2.0 for a `SEMVER` range and for the npm, Go and crates.io
/// `ECOSYSTEM` ranges, PEP 440 for PyPI's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Semver { strip_v: bool },
    Pep440,
}

impl Order {
    /// The order of a range of `kind` (`SEMVER` or `ECOSYSTEM`) in `ecosystem`; None for any other
    /// kind (`GIT`) or a counted ecosystem.
    pub fn of(kind: &str, ecosystem: Ecosystem) -> Option<Self> {
        let strip_v = ecosystem == Ecosystem::Go;
        match (kind, ecosystem) {
            (_, Ecosystem::Counted(_)) => None,
            ("SEMVER", _) | ("ECOSYSTEM", Ecosystem::Npm | Ecosystem::Go | Ecosystem::CratesIo) => {
                Some(Self::Semver { strip_v })
            }
            ("ECOSYSTEM", Ecosystem::PyPi) => Some(Self::Pep440),
            _ => None,
        }
    }

    /// `text` in this order; None when it does not parse, so it is never guessed.
    pub fn parse(self, text: &str) -> Option<Version> {
        match self {
            Self::Semver { strip_v } => {
                let text = if strip_v {
                    text.strip_prefix('v').unwrap_or(text)
                } else {
                    text
                };
                let mut version = semver::Version::parse(text).ok()?;
                // SemVer precedence ignores build metadata; the crate's own order does not.
                version.build = semver::BuildMetadata::EMPTY;
                Some(Version::Semver(version))
            }
            Self::Pep440 => text.parse().ok().map(Version::Pep440),
        }
    }
}
