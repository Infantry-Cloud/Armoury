//! Registry access: tags, manifests and their digests through oci-client; the catalog lives in `catalog`.

mod catalog;
pub mod media;
mod referrers;

use std::collections::{BTreeMap, BTreeSet};

use armoury_httpapi::models::FailureCode;
use oci_client::{
    Client, Reference,
    client::{ClientConfig, ClientProtocol},
    errors::{OciDistributionError, OciErrorCode},
    manifest::OciManifest,
    secrets::RegistryAuth,
};
use reqwest::Url;

use super::{Failure, packages::Known, providers::transport};

/// Tags read per `tags/list` call.
const TAG_PAGE: usize = 100;

/// One catalog page: repository names, and where the next page starts while more exist (the
/// registry's own next link, or the last name of a full page without one).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CatalogPage {
    pub repositories: Vec<String>,
    pub next: Option<String>,
}

/// One artifact of a repository: its manifest digest, every tag that names it and its media type
/// (None when the manifest was not readable).
#[derive(Debug, PartialEq, Eq)]
pub struct Image {
    pub digest: String,
    pub tags: Vec<String>,
    pub media_type: Option<String>,
}

/// What a pull by another client (Syft) needs: `host[:port]`, plain http or not, and the auth.
pub struct PullAccess {
    pub authority: String,
    pub http: bool,
    pub auth: RegistryAuth,
}

pub struct Registry {
    base: Url,
    http: reqwest::Client,
    oci: Client,
    auth: RegistryAuth,
    catalog_token: Option<String>,
}

impl Registry {
    /// `base` is `scheme://host[:port]`; http only when the connection URL says so.
    pub fn new(base: Url, auth: RegistryAuth, http: reqwest::Client) -> Result<Self, Failure> {
        let protocol = if base.scheme() == "http" {
            ClientProtocol::Http
        } else {
            ClientProtocol::Https
        };
        let config = ClientConfig {
            protocol,
            read_timeout: Some(std::time::Duration::from_secs(30)),
            connect_timeout: Some(std::time::Duration::from_secs(10)),
            ..ClientConfig::default()
        };
        let oci = Client::try_from(config).map_err(|error| oci_failure(&error))?;
        Ok(Self {
            base,
            http,
            oci,
            auth,
            catalog_token: None,
        })
    }

    fn host(&self) -> String {
        match (self.base.host_str(), self.base.port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (Some(host), None) => host.to_owned(),
            (None, _) => String::new(),
        }
    }

    pub fn pull_access(&self) -> PullAccess {
        PullAccess {
            authority: self.host(),
            http: self.base.scheme() == "http",
            auth: self.auth.clone(),
        }
    }

    /// Checks that `repository` exists and the credentials may read it.
    pub async fn exists(&self, repository: &str) -> Result<(), Failure> {
        let reference = self.reference(repository, "latest");
        self.oci
            .list_tags(&reference, &self.auth, Some(1), None)
            .await
            .map(|_| ())
            .map_err(|error| oci_failure(&error))
    }

    /// The secrets this client sends: its credentials, their Basic form and the catalog token.
    pub fn secrets(&self) -> Vec<String> {
        let mut secrets = match &self.auth {
            RegistryAuth::Basic(user, password) => {
                vec![password.clone(), super::basic_header_value(user, password)]
            }
            RegistryAuth::Bearer(token) => vec![token.clone()],
            RegistryAuth::Anonymous => Vec::new(),
        };
        secrets.extend(self.catalog_token.clone());
        secrets
    }

    /// Every tag of `repository` by manifest digest, with its media type from `known` or else the
    /// manifest; a tag or digest that vanished meanwhile is skipped.
    pub async fn images(&self, repository: &str, known: &Known) -> Result<Vec<Image>, Failure> {
        let tags = self.tags(repository).await?;
        let mut by_digest: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        // ponytail: one HEAD per tag and one GET per new digest, one at a time; a repository with
        // thousands of tags is slow (DW-84).
        for tag in tags {
            let reference = self.reference(repository, &tag);
            match self.oci.fetch_manifest_digest(&reference, &self.auth).await {
                Ok(digest) if is_sha256(&digest) => {
                    by_digest.entry(digest).or_default().insert(tag);
                }
                Ok(digest) => {
                    tracing::warn!(repository, tag, digest, "a manifest digest is not SHA-256");
                }
                Err(error) if oci_failure(&error).code == FailureCode::NotFound => {}
                Err(error) => return Err(oci_failure(&error)),
            }
        }
        let mut images = Vec::with_capacity(by_digest.len());
        for (digest, tags) in by_digest {
            let media_type = match known.get(&digest) {
                Some(media_type) => Some(media_type.clone()),
                None => match self.media_type(repository, &digest).await {
                    Ok(media_type) => media_type,
                    Err(failure) if failure.code == FailureCode::NotFound => continue,
                    Err(failure) => return Err(failure),
                },
            };
            images.push(Image {
                digest,
                tags: tags.into_iter().collect(),
                media_type,
            });
        }
        Ok(images)
    }

    /// The media type of the manifest `digest` names; None for a body that fails its digest or
    /// is no manifest, so the artifact counts as an image and is read again in the next run.
    async fn media_type(&self, repository: &str, digest: &str) -> Result<Option<String>, Failure> {
        let reference =
            Reference::with_digest(self.host(), repository.to_owned(), digest.to_owned());
        match self
            .oci
            .pull_manifest_raw(&reference, &self.auth, &media::ACCEPTED)
            .await
        {
            Ok((body, _)) => Ok(media::classify(&body)),
            Err(error) => {
                let failure = oci_failure(&error);
                if failure.code != FailureCode::InvalidResponse {
                    return Err(failure);
                }
                let failure = failure.redacted(&self.secrets());
                tracing::warn!(repository, digest, %failure.message, "a manifest is unreadable");
                Ok(None)
            }
        }
    }

    /// Every tag once: pages continue while one adds a new tag, so a registry that caps its pages
    /// below `n` is read to the end, and one that ignores `last` is read only twice.
    async fn tags(&self, repository: &str) -> Result<BTreeSet<String>, Failure> {
        let mut tags = BTreeSet::new();
        let mut last: Option<String> = None;
        loop {
            let reference = self.reference(repository, "latest");
            let page = self
                .oci
                .list_tags(&reference, &self.auth, Some(TAG_PAGE), last.as_deref())
                .await
                .map_err(|error| oci_failure(&error))?;
            let page_last = page.tags.last().cloned();
            let before = tags.len();
            tags.extend(page.tags);
            if tags.len() == before {
                return Ok(tags);
            }
            last = page_last;
        }
    }

    /// The manifest (image or index) that `digest` names in `repository`.
    pub async fn manifest(&self, repository: &str, digest: &str) -> Result<OciManifest, Failure> {
        let reference =
            Reference::with_digest(self.host(), repository.to_owned(), digest.to_owned());
        self.oci
            .pull_manifest(&reference, &self.auth)
            .await
            .map(|(manifest, _)| manifest)
            .map_err(|error| oci_failure(&error))
    }

    fn reference(&self, repository: &str, tag: &str) -> Reference {
        Reference::with_tag(self.host(), repository.to_owned(), tag.to_owned())
    }
}

fn is_sha256(digest: &str) -> bool {
    digest.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The failure code of an oci-client error.
fn oci_failure(error: &OciDistributionError) -> Failure {
    let message = error.to_string();
    let code = match error {
        OciDistributionError::RequestError(error) if error.is_decode() => {
            FailureCode::InvalidResponse
        }
        OciDistributionError::RequestError(error) => return transport("the registry", error),
        OciDistributionError::UnauthorizedError { .. }
        | OciDistributionError::AuthenticationFailure(_) => FailureCode::Unauthorized,
        OciDistributionError::RegistryError { envelope, .. } => {
            match envelope.errors.first().map(|error| &error.code) {
                Some(OciErrorCode::Unauthorized | OciErrorCode::Denied) => {
                    FailureCode::Unauthorized
                }
                Some(
                    OciErrorCode::NameUnknown
                    | OciErrorCode::ManifestUnknown
                    | OciErrorCode::NotFound,
                ) => FailureCode::NotFound,
                _ => FailureCode::ProviderError,
            }
        }
        OciDistributionError::ServerError { code, .. } => match code {
            401 | 403 => FailureCode::Unauthorized,
            404 => FailureCode::NotFound,
            _ => FailureCode::ProviderError,
        },
        _ => FailureCode::InvalidResponse,
    };
    Failure::new(code, message)
}

#[cfg(test)]
mod tests;
