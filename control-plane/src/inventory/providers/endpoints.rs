//! The provider API base URLs and their HTTP client, from the environment.

use std::time::Duration;

use reqwest::Url;

/// The provider API base URLs; the `ARMOURY_TEST_*` overrides exist for tests only.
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

impl Endpoints {
    /// The public provider APIs, unless a test-only variable names another URL.
    pub fn from_env() -> Result<Self, String> {
        let required = |name: &str, default: &str| -> Result<Url, String> {
            url(name, Some(default))?.ok_or_else(|| format!("{name} has no value"))
        };
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| format!("provider HTTP client: {error}"))?;
        Ok(Self {
            http,
            ecr: url("ARMOURY_TEST_ECR_URL", None)?,
            artifact_registry: required(
                "ARMOURY_TEST_ARTIFACT_REGISTRY_URL",
                "https://artifactregistry.googleapis.com",
            )?,
            google_token: required(
                "ARMOURY_TEST_GOOGLE_TOKEN_URL",
                "https://oauth2.googleapis.com/token",
            )?,
            docker_hub: required("ARMOURY_TEST_DOCKER_HUB_URL", "https://hub.docker.com")?,
            provider_registry: url("ARMOURY_TEST_PROVIDER_REGISTRY_URL", None)?,
        })
    }
}

/// The URL of the test-only variable `name`, else `default`.
fn url(name: &str, default: Option<&str>) -> Result<Option<Url>, String> {
    let set = std::env::var(name).ok().filter(|value| !value.is_empty());
    if let Some(value) = &set {
        tracing::warn!(
            variable = name,
            url = value,
            "a test-only provider endpoint is set"
        );
    }
    set.or(default.map(str::to_owned))
        .map(|value| Url::parse(&value).map_err(|error| format!("{name} {value:?}: {error}")))
        .transpose()
}
