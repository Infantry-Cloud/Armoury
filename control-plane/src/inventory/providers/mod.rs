//! Provider APIs: the provider a URL host names, its token exchange and its repository listing.

mod artifact_registry;
mod docker_hub;
mod ecr;

use armoury_httpapi::models::{AuthType, FailureCode, Provider};
use oci_client::secrets::RegistryAuth;
use reqwest::{RequestBuilder, StatusCode, Url};
use serde::de::DeserializeOwned;

use super::{Credentials, Failure};

/// The provider API base URLs; `main.rs` sets them, with overrides for tests only.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub http: reqwest::Client,
    /// None: the regional `https://api.ecr.<region>.amazonaws.com`.
    pub ecr: Option<Url>,
    pub artifact_registry: Url,
    pub google_token: Url,
    pub docker_hub: Url,
    /// Tests only: the registry of every provider target (a local stub).
    pub provider_registry: Option<Url>,
}

/// One page of a provider listing: full repository names in the registry, and the next token.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ProviderPage {
    pub repositories: Vec<String>,
    pub next: Option<String>,
}

/// The provider that the connection URL host names, with what its API needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderTarget {
    Ecr {
        registry_id: String,
        region: String,
    },
    ArtifactRegistry {
        location: String,
        project: String,
        repository: String,
    },
    DockerHub {
        namespace: String,
    },
}

const DOCKER_HUB_HOSTS: [&str; 4] = [
    "docker.io",
    "index.docker.io",
    "registry-1.docker.io",
    "hub.docker.com",
];

impl ProviderTarget {
    /// `<id>.dkr.ecr.<region>.amazonaws.com`, `<location>-docker.pkg.dev/<project>/<repository>`
    /// or `docker.io/<namespace>`; None for any other URL.
    pub fn detect(url: &Url) -> Option<Self> {
        let host = url.host_str()?.to_ascii_lowercase();
        let path: Vec<&str> = url
            .path_segments()
            .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
            .unwrap_or_default();
        if let Some(rest) = host.strip_suffix(".amazonaws.com") {
            let parts: Vec<&str> = rest.split('.').collect();
            return match parts.as_slice() {
                [id, "dkr", "ecr", region]
                    if id.len() == 12 && id.bytes().all(|byte| byte.is_ascii_digit()) =>
                {
                    Some(Self::Ecr {
                        registry_id: (*id).to_owned(),
                        region: (*region).to_owned(),
                    })
                }
                _ => None,
            };
        }
        if let Some(location) = host.strip_suffix("-docker.pkg.dev") {
            return match path.as_slice() {
                [project, repository] if !location.is_empty() => Some(Self::ArtifactRegistry {
                    location: location.to_owned(),
                    project: (*project).to_owned(),
                    repository: (*repository).to_owned(),
                }),
                _ => None,
            };
        }
        if DOCKER_HUB_HOSTS.contains(&host.as_str()) {
            return match path.as_slice() {
                [namespace] => Some(Self::DockerHub {
                    namespace: (*namespace).to_owned(),
                }),
                _ => None,
            };
        }
        None
    }

    pub fn provider(&self) -> Provider {
        match self {
            Self::Ecr { .. } => Provider::Ecr,
            Self::ArtifactRegistry { .. } => Provider::ArtifactRegistry,
            Self::DockerHub { .. } => Provider::DockerHub,
        }
    }

    /// The auth types that the provider accepts with the same read-only credentials.
    pub fn admits(&self, auth_type: AuthType) -> bool {
        match self {
            Self::Ecr { .. } => auth_type == AuthType::Aws,
            Self::ArtifactRegistry { .. } => auth_type == AuthType::Google,
            Self::DockerHub { .. } => matches!(auth_type, AuthType::Basic | AuthType::Anonymous),
        }
    }

    /// The registry host of the target (`host[:port]`, and http for a test stub).
    pub fn registry(&self, url: &Url, endpoints: &Endpoints) -> Url {
        if let Some(stub) = &endpoints.provider_registry {
            return stub.clone();
        }
        let mut registry = url.clone();
        registry.set_path("");
        if let Self::DockerHub { .. } = self
            && let Ok(hub) = Url::parse("https://registry-1.docker.io")
        {
            return hub;
        }
        registry
    }
}

/// A provider with its exchanged tokens, ready to list repositories.
pub enum ProviderSession {
    Ecr(ecr::Session),
    ArtifactRegistry(artifact_registry::Session),
    DockerHub(docker_hub::Session),
}

impl ProviderSession {
    /// Exchanges the credentials for the provider's tokens; gives the registry auth too.
    pub async fn open(
        target: &ProviderTarget,
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<(Self, RegistryAuth), Failure> {
        Ok(match target {
            ProviderTarget::Ecr {
                registry_id,
                region,
            } => {
                let (session, auth) =
                    ecr::Session::open(registry_id, region, credentials, endpoints).await?;
                (Self::Ecr(session), auth)
            }
            ProviderTarget::ArtifactRegistry {
                location,
                project,
                repository,
            } => {
                let (session, auth) = artifact_registry::Session::open(
                    [location, project, repository],
                    credentials,
                    endpoints,
                )
                .await?;
                (Self::ArtifactRegistry(session), auth)
            }
            ProviderTarget::DockerHub { namespace } => {
                let (session, auth) =
                    docker_hub::Session::open(namespace, credentials, endpoints).await?;
                (Self::DockerHub(session), auth)
            }
        })
    }

    /// The tokens this session obtained (ECR's is the registry password, kept by the registry).
    pub fn secrets(&self) -> Vec<String> {
        let token = match self {
            Self::Ecr(_) => None,
            Self::ArtifactRegistry(session) => session.secret(),
            Self::DockerHub(session) => session.secret(),
        };
        token.map(str::to_owned).into_iter().collect()
    }

    /// One page of repositories after `token` (the previous page's `next`).
    pub async fn list(
        &self,
        endpoints: &Endpoints,
        token: Option<&str>,
    ) -> Result<ProviderPage, Failure> {
        match self {
            Self::Ecr(session) => session.list(endpoints, token).await,
            Self::ArtifactRegistry(session) => session.list(endpoints, token).await,
            Self::DockerHub(session) => session.list(endpoints, token).await,
        }
    }
}

/// A transport failure: the connection, TLS or a timeout.
pub fn transport(what: &str, error: &reqwest::Error) -> Failure {
    Failure::new(
        FailureCode::Unreachable,
        format!("{what} did not answer: {error}"),
    )
}

/// The failure code of a provider API answer that is not a success.
pub fn status_failure(what: &str, status: StatusCode, body: &str) -> Failure {
    let code = match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => FailureCode::Unauthorized,
        StatusCode::BAD_REQUEST if refused_credentials(body) => FailureCode::Unauthorized,
        // A Go module proxy answers 410 for a module it does not have.
        StatusCode::NOT_FOUND | StatusCode::GONE => FailureCode::NotFound,
        _ => FailureCode::ProviderError,
    };
    Failure::new(code, format!("{what} answered {status}: {}", body.trim()))
}

/// ECR and Google answer 400, not 401, when they refuse the credentials.
fn refused_credentials(body: &str) -> bool {
    [
        "UnrecognizedClientException",
        "InvalidSignatureException",
        "AccessDeniedException",
        "invalid_grant",
        "unauthorized_client",
    ]
    .iter()
    .any(|code| body.contains(code))
}

/// Sends `request` and reads a JSON answer, with each failure mapped to its code.
async fn json<T: DeserializeOwned>(what: &str, request: RequestBuilder) -> Result<T, Failure> {
    let response = request
        .send()
        .await
        .map_err(|error| transport(what, &error))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| transport(what, &error))?;
    if !status.is_success() {
        return Err(status_failure(what, status, &body));
    }
    serde_json::from_str(&body).map_err(|error| {
        Failure::new(
            FailureCode::InvalidResponse,
            format!("{what} answered JSON that is not as expected: {error}"),
        )
    })
}

/// A credential field that the auth type needs; validation makes it present before a call.
fn field<'a>(value: &'a Option<String>, name: &str) -> Result<&'a str, Failure> {
    value.as_deref().ok_or_else(|| {
        Failure::new(
            FailureCode::Unauthorized,
            format!("the credentials have no {name}"),
        )
    })
}

#[cfg(test)]
mod tests;
