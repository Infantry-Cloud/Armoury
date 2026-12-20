//! The connector collection: one opened connection of any kind (registry, npm, PyPI, Maven, Cargo,
//! Go), so enumeration and the SBOM job never branch on the ecosystem themselves.

use std::path::Path;

use armoury_httpapi::models::{ConnectionKind, ConnectionTestResult, FailureCode};

use super::{
    Credentials, Error, Failure, Target,
    discovery::{Cursor, Page, Session},
    packages::{self, Cargo, Feed, Go, Known, Maven, Npm, Published, Pypi},
    providers::Endpoints,
    registry::PullAccess,
    sbom::syft::{artifact_source, package_call, platform, syft_call},
};

/// One artifact of a listed name: a registry digest with its tags and media type, or a package
/// version.
#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub digest: String,
    pub tags: Vec<String>,
    pub version: Option<String>,
    /// None for a package, and for a registry manifest that was not readable.
    pub media_type: Option<String>,
}

/// What a connection's artifacts are: the type (a registry's `oci_artifact`s come from their media
/// type) and, for a package, its ecosystem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactKind {
    pub artifact_type: &'static str,
    pub ecosystem: Option<&'static str>,
}

/// Syft's argv and whole environment for one artifact, the secrets to keep out of its errors, the
/// caveats of its SBOM and the package it publishes when Syft may not list it itself.
pub struct SyftInput {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub secrets: Vec<String>,
    pub caveats: Vec<String>,
    pub published: Option<Published>,
}

/// The stored artifact that the SBOM job makes Syft's input for.
pub struct Subject<'a> {
    pub repository: &'a str,
    pub digest: &'a str,
    pub version: Option<&'a str>,
    pub media_type: Option<&'a str>,
}

pub enum Connector {
    Registry(Box<Session>),
    Npm(Npm),
    Pypi(Pypi),
    Maven(Maven),
    Cargo(Cargo),
    Go(Go),
}

impl Connector {
    pub async fn open(
        target: &Target,
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<Self, Failure> {
        let feed = || Feed::new(target, credentials, endpoints.http.clone());
        Ok(match target.kind {
            ConnectionKind::Registry => Self::Registry(Box::new(
                Session::open(target, credentials, endpoints).await?,
            )),
            ConnectionKind::Npm => Self::Npm(Npm::new(feed())),
            ConnectionKind::Pypi => Self::Pypi(Pypi::new(feed())),
            ConnectionKind::Maven => Self::Maven(Maven::new(feed())),
            ConnectionKind::Cargo => Self::Cargo(Cargo::new(feed())),
            ConnectionKind::Go => Self::Go(Go::new(feed())),
        })
    }

    /// What this connector obtained or sends that must stay out of a message.
    pub fn secrets(&self) -> Vec<String> {
        match self {
            Self::Registry(session) => session.secrets(),
            Self::Npm(npm) => npm.feed().secrets(),
            Self::Pypi(pypi) => pypi.feed().secrets(),
            Self::Maven(maven) => maven.feed().secrets(),
            Self::Cargo(cargo) => cargo.feed().secrets(),
            Self::Go(go) => go.feed().secrets(),
        }
    }

    /// A registry's address and auth for another client (cosign); None for a package feed.
    pub fn pull_access(&self) -> Option<PullAccess> {
        match self {
            Self::Registry(session) => Some(session.pull_access()),
            _ => None,
        }
    }

    pub fn artifact_kind(&self) -> ArtifactKind {
        let package = |ecosystem| ArtifactKind {
            artifact_type: "package",
            ecosystem: Some(ecosystem),
        };
        match self {
            Self::Registry(_) => ArtifactKind {
                artifact_type: "image",
                ecosystem: None,
            },
            Self::Npm(_) => package("npm"),
            Self::Pypi(_) => package("pypi"),
            Self::Maven(_) => package("maven"),
            Self::Cargo(_) => package("cargo"),
            Self::Go(_) => package("go"),
        }
    }

    /// Whether `items` reads what enumeration recorded (`Known`): a registry's media types by
    /// digest, or a measuring feed's digests by version.
    pub fn reads_known(&self) -> bool {
        matches!(self, Self::Registry(_) | Self::Maven(_) | Self::Go(_))
    }

    /// "Test connection": reach and authenticate, then check what the filter or mode needs.
    pub async fn test(&mut self, target: &Target) -> ConnectionTestResult {
        let outcome = match self {
            Self::Registry(session) => return session.test(target).await,
            Self::Npm(npm) => npm.test(&target.repositories).await,
            Self::Pypi(pypi) => pypi.test(&target.repositories).await,
            Self::Maven(maven) => maven.test(&target.repositories).await,
            Self::Cargo(cargo) => cargo.test(&target.repositories).await,
            Self::Go(go) => go.test(&target.repositories).await,
        };
        let mut result = ConnectionTestResult::new(outcome.is_ok(), false);
        if let Err(failure) = outcome {
            result.code = Some(failure.code);
            result.message = Some(failure.message);
        }
        result
    }

    /// The page of names at `cursor`.
    pub async fn next_page(&mut self, target: &Target, cursor: &Cursor) -> Result<Page, Failure> {
        match self {
            Self::Registry(session) => session.next_page(target, cursor).await,
            Self::Npm(npm) => npm.next_page(&target.repositories, cursor).await,
            Self::Pypi(_) => Ok(Pypi::next_page(&target.repositories, cursor)),
            Self::Maven(maven) => maven.next_page(&target.repositories, cursor).await,
            Self::Cargo(_) => Ok(Cargo::next_page(&target.repositories, cursor)),
            Self::Go(_) => Ok(Go::next_page(&target.repositories, cursor)),
        }
    }

    /// The artifacts of `name`; None when the source does not have it (a `listed` name the
    /// registry refuses counts too: GHCR answers 401, not 404, for a name it does not have).
    /// `known` holds what enumeration recorded when the connector `reads_known`.
    pub async fn items(
        &self,
        name: &str,
        listed: bool,
        known: &Known,
    ) -> Result<Option<Vec<Item>>, Failure> {
        match self {
            Self::Registry(session) => match session.images(name, known).await {
                Ok(images) => Ok(Some(
                    images
                        .into_iter()
                        .map(|image| Item {
                            digest: image.digest,
                            tags: image.tags,
                            version: None,
                            media_type: image.media_type,
                        })
                        .collect(),
                )),
                Err(failure)
                    if failure.code == FailureCode::NotFound
                        || (listed && failure.code == FailureCode::Unauthorized) =>
                {
                    Ok(None)
                }
                Err(failure) => Err(failure),
            },
            Self::Npm(npm) => npm.items(name).await,
            Self::Pypi(pypi) => pypi.items(name).await,
            Self::Maven(maven) => maven.items(name, known).await,
            Self::Cargo(cargo) => cargo.items(name).await,
            Self::Go(go) => go.items(name, known).await,
        }
    }

    /// The failure of a run whose listed names the source does not have.
    pub fn missing(&self, names: &[String]) -> Failure {
        let (source, what) = match self {
            Self::Registry(_) => ("registry", "repository"),
            Self::Npm(_) | Self::Pypi(_) | Self::Maven(_) | Self::Cargo(_) | Self::Go(_) => {
                ("feed", "package")
            }
        };
        Failure::new(
            FailureCode::NotFound,
            format!(
                "the {source} has no {what} {}, or refuses to read it",
                names.join(", ")
            ),
        )
    }

    /// Syft's input for `subject` in the run folder `run`: Syft pulls an image or OCI artifact; a
    /// package archive is fetched, checked and (except a JAR or POM) unpacked here first.
    pub async fn syft_input(&self, subject: &Subject<'_>, run: &Path) -> Result<SyftInput, Error> {
        let secrets = self.secrets();
        let refused = |failure: Failure| Error::Registry(failure.redacted(&secrets));
        let (feed, located, published) = match self {
            Self::Registry(session) => {
                let source = subject.media_type.and_then(artifact_source);
                // Only an image index needs a platform; an OCI artifact source has none.
                let platform = match source {
                    Some(_) => None,
                    None => {
                        let manifest = session
                            .manifest(subject.repository, subject.digest)
                            .await
                            .map_err(refused)?;
                        platform(&manifest)
                    }
                };
                let access = session.pull_access();
                let (args, env) = syft_call(
                    &access,
                    subject.repository,
                    subject.digest,
                    platform.as_deref(),
                    source,
                    run,
                );
                return Ok(SyftInput {
                    args,
                    env,
                    secrets,
                    caveats: Vec::new(),
                    published: None,
                });
            }
            Self::Npm(npm) => {
                let version = subject.version.unwrap_or_default();
                let located = npm
                    .locate(subject.repository, version, subject.digest)
                    .await;
                (npm.feed(), located.map_err(refused)?, None)
            }
            Self::Pypi(pypi) => {
                let located = pypi.locate(subject.repository, subject.digest).await;
                (pypi.feed(), located.map_err(refused)?, None)
            }
            Self::Maven(maven) => {
                let version = subject.version.unwrap_or_default();
                let located = maven
                    .locate(subject.repository, version, subject.digest)
                    .await;
                (maven.feed(), located.map_err(refused)?, None)
            }
            Self::Cargo(cargo) => {
                let version = subject.version.unwrap_or_default();
                let located = cargo
                    .locate(subject.repository, version, subject.digest)
                    .await;
                let (located, published) = located.map_err(refused)?;
                (cargo.feed(), located, Some(published))
            }
            Self::Go(go) => {
                let version = subject.version.unwrap_or_default();
                let published = Go::published(subject.repository, version);
                let located = go.locate(subject.repository, version);
                (go.feed(), located, Some(published))
            }
        };
        let (reference, caveats) = packages::fetch(feed, located, subject.digest, run)
            .await
            .map_err(|error| match error {
                Error::Registry(failure) => refused(failure),
                other => other,
            })?;
        let version = subject.version.unwrap_or_default();
        let (args, env) = package_call(&reference, subject.repository, version, run);
        Ok(SyftInput {
            args,
            env,
            secrets,
            caveats,
            published,
        })
    }
}
