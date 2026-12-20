//! Discovery: one opened registry (and provider), its repository pages by mode, and "Test connection".

use armoury_httpapi::models::{AuthType, ConnectionTestResult, DiscoveryMode, FailureCode};
use oci_client::{manifest::OciManifest, secrets::RegistryAuth};
use serde::{Deserialize, Serialize};

use super::{
    Credentials, Failure, Target,
    packages::Known,
    providers::{Endpoints, ProviderSession},
    registry::{Image, PullAccess, Registry},
};

/// Repositories per discovery page; each page commits in its own transaction.
pub const PAGE_SIZE: usize = 100;

/// Where enumeration resumes: the repository-list entry, the catalog or provider token in it, and
/// how many repositories of that page are recorded already.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Cursor {
    #[serde(default)]
    pub entry: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skip: usize,
    /// Listed repositories that the registry does not have, reported after the last page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// One page of repositories; `next` is None after the last page.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub repositories: Vec<String>,
    pub next: Option<Cursor>,
    /// Names the admin listed: a missing one is reported, not a repository that just went away.
    pub listed: bool,
}

/// An opened connection: the registry client and, when the auth or mode needs one, the provider.
pub struct Session {
    registry: Registry,
    provider: Option<ProviderSession>,
    endpoints: Endpoints,
}

impl Session {
    pub async fn open(
        target: &Target,
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<Self, Failure> {
        let needs_provider = matches!(target.auth_type, AuthType::Aws | AuthType::Google)
            || target.mode == DiscoveryMode::Provider;
        let (provider, auth) = match &target.provider {
            Some(provider) if needs_provider => {
                let (session, auth) =
                    ProviderSession::open(provider, credentials, endpoints).await?;
                (Some(session), auth)
            }
            _ if needs_provider => {
                return Err(Failure::new(
                    FailureCode::ProviderError,
                    "the URL names no known provider",
                ));
            }
            _ => match (&credentials.username, &credentials.password) {
                (Some(user), Some(password)) if target.auth_type == AuthType::Basic => {
                    (None, RegistryAuth::Basic(user.clone(), password.clone()))
                }
                _ => (None, RegistryAuth::Anonymous),
            },
        };
        let base = match &target.provider {
            Some(provider) => provider.registry(&target.url, endpoints),
            None => {
                let mut base = target.url.clone();
                base.set_path("");
                base
            }
        };
        Ok(Self {
            registry: Registry::new(base, auth, endpoints.http.clone())?,
            provider,
            endpoints: endpoints.clone(),
        })
    }

    /// What this session obtained or sends that must stay out of a message.
    pub fn secrets(&self) -> Vec<String> {
        let mut secrets = self.registry.secrets();
        if let Some(provider) = &self.provider {
            secrets.extend(provider.secrets());
        }
        secrets
    }

    /// The registry and auth of this session, for Syft (after any provider token exchange).
    pub fn pull_access(&self) -> PullAccess {
        self.registry.pull_access()
    }

    pub async fn manifest(&self, repository: &str, digest: &str) -> Result<OciManifest, Failure> {
        self.registry.manifest(repository, digest).await
    }

    /// True when the registry lists a Sigstore bundle for `digest`; Err when a read failed.
    pub async fn lists_signature_bundle(&self, repo: &str, digest: &str) -> Result<bool, Failure> {
        self.registry.lists_signature_bundle(repo, digest).await
    }

    pub async fn images(&self, repository: &str, known: &Known) -> Result<Vec<Image>, Failure> {
        self.registry.images(repository, known).await
    }

    /// The page at `cursor` in the connection's discovery mode.
    pub async fn next_page(&mut self, target: &Target, cursor: &Cursor) -> Result<Page, Failure> {
        match target.mode {
            DiscoveryMode::Catalog => {
                let page = self
                    .registry
                    .catalog(cursor.after.as_deref(), PAGE_SIZE)
                    .await?;
                Ok(Page {
                    repositories: page.repositories,
                    next: page.next.map(|after| Cursor {
                        after: Some(after),
                        ..Cursor::default()
                    }),
                    listed: false,
                })
            }
            DiscoveryMode::Provider => {
                let provider = self.provider.as_ref().ok_or_else(|| {
                    Failure::new(FailureCode::ProviderError, "the URL names no provider")
                })?;
                let page = provider
                    .list(&self.endpoints, cursor.after.as_deref())
                    .await?;
                Ok(Page {
                    repositories: page.repositories,
                    next: page.next.map(|after| Cursor {
                        after: Some(after),
                        ..Cursor::default()
                    }),
                    listed: false,
                })
            }
            DiscoveryMode::RepositoryList => self.list_page(&target.repositories, cursor).await,
        }
    }

    /// A name is one page; a prefix (`team/`) reads the catalog from `last=<prefix>` while it matches.
    async fn list_page(&mut self, entries: &[String], cursor: &Cursor) -> Result<Page, Failure> {
        let following = |entry: usize| {
            (entry + 1 < entries.len()).then(|| Cursor {
                entry: entry + 1,
                ..Cursor::default()
            })
        };
        let Some(entry) = entries.get(cursor.entry) else {
            return Ok(Page::default());
        };
        if !entry.ends_with('/') {
            return Ok(Page {
                repositories: vec![entry.clone()],
                next: following(cursor.entry),
                listed: true,
            });
        }
        let last = cursor.after.as_deref().unwrap_or(entry);
        let page = self.registry.catalog(Some(last), PAGE_SIZE).await?;
        let past = page
            .repositories
            .iter()
            .any(|name| !name.starts_with(entry.as_str()) && name.as_str() > entry.as_str());
        let repositories = page
            .repositories
            .into_iter()
            .filter(|name| name.starts_with(entry.as_str()))
            .collect();
        let next = match page.next {
            Some(after) if !past => Some(Cursor {
                entry: cursor.entry,
                after: Some(after),
                ..Cursor::default()
            }),
            _ => following(cursor.entry),
        };
        Ok(Page {
            repositories,
            next,
            listed: false,
        })
    }

    /// "Test connection": reach and authenticate, then check what the discovery mode needs.
    pub async fn test(&mut self, target: &Target) -> ConnectionTestResult {
        let catalog = match self.registry.catalog(None, 1).await {
            Ok(_) => Ok(true),
            Err(failure) if failure.code == FailureCode::NoCatalog => Ok(false),
            Err(failure) => Err(failure),
        };
        let has_catalog = *catalog.as_ref().unwrap_or(&false);
        let prefixes = target.repositories.iter().any(|entry| entry.ends_with('/'));
        let outcome = match target.mode {
            DiscoveryMode::Catalog => catalog.and_then(|found| needs_catalog(found, target)),
            DiscoveryMode::RepositoryList if prefixes => {
                catalog.and_then(|found| needs_catalog(found, target))
            }
            DiscoveryMode::RepositoryList => match target.repositories.first() {
                Some(name) => self.registry.exists(name).await,
                None => Ok(()),
            },
            DiscoveryMode::Provider => self.provider_readable().await,
        };
        let mut result = ConnectionTestResult::new(outcome.is_ok(), has_catalog);
        if let Err(failure) = outcome {
            if failure.code == FailureCode::NoCatalog {
                result.suggested_mode = Some(suggested_mode(target));
            }
            result.code = Some(failure.code);
            result.message = Some(failure.message);
        }
        result
    }

    /// The provider lists, and the registry reads the first repository it names.
    async fn provider_readable(&self) -> Result<(), Failure> {
        let provider = self
            .provider
            .as_ref()
            .ok_or_else(|| Failure::new(FailureCode::ProviderError, "the URL names no provider"))?;
        let page = provider.list(&self.endpoints, None).await?;
        match page.repositories.first() {
            Some(repository) => self.registry.exists(repository).await,
            None => Ok(()),
        }
    }
}

fn needs_catalog(found: bool, target: &Target) -> Result<(), Failure> {
    if found {
        return Ok(());
    }
    let mode = suggested_mode(target);
    Err(Failure::new(
        FailureCode::NoCatalog,
        format!("the registry has no catalog endpoint; use the {mode} mode"),
    ))
}

/// Without a catalog: the provider API for a known host, else a list of repository names.
fn suggested_mode(target: &Target) -> DiscoveryMode {
    if target.provider.is_some() {
        DiscoveryMode::Provider
    } else {
        DiscoveryMode::RepositoryList
    }
}
