//! Docker Hub: an access token from `/v2/auth/token`, then `namespaces/{ns}/repositories` by page.

use armoury_httpapi::models::FailureCode;
use oci_client::secrets::RegistryAuth;
use serde::Deserialize;
use serde_json::json;

use super::{Endpoints, ProviderPage, json};
use crate::inventory::{Credentials, Failure};

const PAGE_SIZE: u32 = 100;

pub struct Session {
    namespace: String,
    /// None: anonymous, which lists public repositories only.
    token: Option<String>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
}

#[derive(Deserialize)]
struct RepositoriesAnswer {
    #[serde(default)]
    results: Vec<Repository>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Repository {
    name: String,
}

impl Session {
    /// The access token that Docker Hub exchanged, kept out of messages.
    pub fn secret(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub async fn open(
        namespace: &str,
        credentials: &Credentials,
        endpoints: &Endpoints,
    ) -> Result<(Self, RegistryAuth), Failure> {
        let (Some(username), Some(password)) = (&credentials.username, &credentials.password)
        else {
            let session = Self {
                namespace: namespace.to_owned(),
                token: None,
            };
            return Ok((session, RegistryAuth::Anonymous));
        };
        let mut url = endpoints.docker_hub.clone();
        url.set_path("/v2/auth/token");
        let request = endpoints
            .http
            .post(url)
            .json(&json!({"identifier": username, "secret": password}));
        let answer: TokenAnswer = json("Docker Hub", request).await?;
        let session = Self {
            namespace: namespace.to_owned(),
            token: Some(answer.access_token),
        };
        Ok((
            session,
            RegistryAuth::Basic(username.clone(), password.clone()),
        ))
    }

    /// The token is the page number: Docker Hub pages by number and gives `next` while more exist.
    pub async fn list(
        &self,
        endpoints: &Endpoints,
        token: Option<&str>,
    ) -> Result<ProviderPage, Failure> {
        let page: u32 = match token {
            None => 1,
            Some(token) => token.parse().map_err(|_| {
                Failure::new(
                    FailureCode::InvalidResponse,
                    format!("the stored Docker Hub page {token:?} is not a number"),
                )
            })?,
        };
        let mut url = endpoints.docker_hub.clone();
        url.set_path(&format!("/v2/namespaces/{}/repositories", self.namespace));
        let mut request = endpoints
            .http
            .get(url)
            .query(&[("page_size", PAGE_SIZE), ("page", page)]);
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let answer: RepositoriesAnswer = json("Docker Hub", request).await?;
        Ok(ProviderPage {
            repositories: answer
                .results
                .into_iter()
                .map(|repository| format!("{}/{}", self.namespace, repository.name))
                .collect(),
            next: answer
                .next
                .filter(|next| !next.is_empty())
                .map(|_| (page + 1).to_string()),
        })
    }
}
