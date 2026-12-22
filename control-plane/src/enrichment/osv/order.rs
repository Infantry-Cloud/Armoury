//! The version order of each OSV ecosystem (Stories 4.13 and 4.14): SemVer 2.0, PEP 440, Maven, NuGet,
//! RubyGems and Packagist, each as its reference implementation orders the versions that it parses.
//! NOTE: a change of an order, a purl mapping, a range rule or the severity needs a new `RULES` in
//! `scan/osv/follow.rs`, or the stored findings stay as they are until the next snapshot.

mod maven;
mod nuget;
mod packagist;
mod rubygems;

use super::ecosystem::Ecosystem;

/// A version in one order; two versions compare only within the same order.
/// NOTE: Maven's order is not total, so never sort versions: std's sort may panic then.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub enum Version {
    Semver(semver::Version),
    Pep440(pep440_rs::Version),
    Maven(maven::Version),
    NuGet(nuget::Version),
    RubyGems(rubygems::Version),
    Packagist(packagist::Version),
}

/// The order of a range in its ecosystem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Semver { strip_v: bool },
    Pep440,
    Maven,
    NuGet,
    RubyGems,
    Packagist,
}

impl Order {
    /// The order of a range of `kind` (`SEMVER` or `ECOSYSTEM`) in `ecosystem`; None for any other
    /// kind (`GIT`). SemVer is also the order of the npm, Go and crates.io `ECOSYSTEM` ranges.
    pub fn of(kind: &str, ecosystem: Ecosystem) -> Option<Self> {
        if !matches!(kind, "SEMVER" | "ECOSYSTEM") {
            return None;
        }
        Some(match ecosystem {
            Ecosystem::Npm | Ecosystem::CratesIo => Self::Semver { strip_v: false },
            Ecosystem::Go => Self::Semver { strip_v: true },
            Ecosystem::PyPi if kind == "SEMVER" => Self::Semver { strip_v: false },
            Ecosystem::PyPi => Self::Pep440,
            Ecosystem::Maven => Self::Maven,
            Ecosystem::NuGet => Self::NuGet,
            Ecosystem::RubyGems => Self::RubyGems,
            Ecosystem::Packagist => Self::Packagist,
        })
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
            Self::Maven => maven::Version::parse(text).map(Version::Maven),
            Self::NuGet => nuget::Version::parse(text).map(Version::NuGet),
            Self::RubyGems => rubygems::Version::parse(text).map(Version::RubyGems),
            Self::Packagist => packagist::Version::parse(text).map(Version::Packagist),
        }
    }
}

#[cfg(test)]
mod tests;
