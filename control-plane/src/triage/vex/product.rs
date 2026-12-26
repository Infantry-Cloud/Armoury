//! What a statement is about: the piece of software and the package in it, each as a purl, and the
//! digest of the software.

use uuid::Uuid;

use super::Error;
use crate::inventory::{DOCKER_HUB_HOSTS, encoded_path, host, purl, pypi_name};

/// A digest algorithm that an artifact can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

/// An artifact as the inventory has it.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Artifact {
    pub artifact_id: Uuid,
    /// `image`, `oci_artifact` or `package`.
    pub artifact_type: String,
    /// The repository, or the name of a package.
    pub repository: String,
    /// `<algorithm>:<hex>`
    pub digest: String,
    pub ecosystem: Option<String>,
    pub version: Option<String>,
    /// The URL of its connection.
    pub url: String,
}

/// The piece of software that a statement is about.
#[derive(Clone, Debug)]
pub struct Software {
    pub id: Uuid,
    pub artifact_type: String,
    pub name: String,
    /// The version of a package, else the digest.
    pub version: String,
    pub purl: String,
    pub algorithm: Algorithm,
    /// The digest in hex.
    pub hash: String,
}

/// The package in it that has the vulnerability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub package_type: String,
    pub name: String,
    /// Can be empty.
    pub version: String,
    /// Without qualifiers and subpath.
    pub purl: Option<String>,
}

impl TryFrom<Artifact> for Software {
    type Error = Error;

    fn try_from(artifact: Artifact) -> Result<Self, Error> {
        let unknown = || Error::Software(artifact.artifact_id);
        let (algorithm, hash) = artifact.digest.split_once(':').ok_or_else(unknown)?;
        let algorithm = match algorithm {
            "sha1" => Algorithm::Sha1,
            "sha256" => Algorithm::Sha256,
            "sha512" => Algorithm::Sha512,
            _ => return Err(unknown()),
        };
        let purl = match (&artifact.ecosystem, &artifact.version) {
            (Some(ecosystem), Some(version)) => {
                feed_purl(ecosystem, &artifact.repository, version).ok_or_else(unknown)?
            }
            _ => oci_purl(&artifact.url, &artifact.repository, &artifact.digest),
        };
        let hash = hash.to_owned();
        Ok(Self {
            id: artifact.artifact_id,
            artifact_type: artifact.artifact_type,
            name: artifact.repository,
            version: artifact.version.unwrap_or(artifact.digest),
            purl,
            algorithm,
            hash,
        })
    }
}

impl Software {
    /// The purl of a feed version with its digest, which tells it from another with the same purl.
    pub fn purl_with_checksum(&self) -> String {
        let algorithm = match self.algorithm {
            Algorithm::Sha1 => "sha1",
            Algorithm::Sha256 => "sha256",
            Algorithm::Sha512 => "sha512",
        };
        format!("{}?checksum={algorithm}:{}", self.purl, self.hash)
    }
}

/// `pkg:oci/<name>@<digest>?repository_url=<host>/<repository>`; every host of Docker Hub is `docker.io`.
fn oci_purl(url: &str, repository: &str, digest: &str) -> String {
    let name = repository.rsplit('/').next().unwrap_or(repository);
    let host = host(url);
    let host = if DOCKER_HUB_HOSTS.contains(&host.as_str()) {
        "docker.io"
    } else {
        &host
    };
    let location = encoded_path(&format!("{host}/{repository}"));
    format!("{}?repository_url={location}", purl("oci", name, digest))
}

/// The purl of a feed's version; None for an ecosystem that no feed has.
fn feed_purl(ecosystem: &str, name: &str, version: &str) -> Option<String> {
    Some(match ecosystem {
        "npm" => purl("npm", name, version),
        "pypi" => purl("pypi", &pypi_name(name), version),
        // The feed names it `group:artifact`.
        "maven" => purl("maven", &name.replacen(':', "/", 1), version),
        "cargo" => purl("cargo", name, version),
        "go" => purl("golang", name, version),
        _ => return None,
    })
}

impl Package {
    /// The purl that Syft gave, as the findings list shows it: without qualifiers and subpath.
    pub fn new(package_type: String, name: String, version: String, purl: Option<&str>) -> Self {
        let purl = purl
            .and_then(|purl| purl.split(['?', '#']).next())
            .filter(|purl| !purl.is_empty())
            .map(str::to_owned);
        Self {
            package_type,
            name,
            version,
            purl,
        }
    }

    /// Its purl, else a generic one, for a format that needs an identifier.
    pub fn identifier(&self) -> String {
        self.purl
            .clone()
            .unwrap_or_else(|| purl("generic", &self.name, &self.version))
    }
}
