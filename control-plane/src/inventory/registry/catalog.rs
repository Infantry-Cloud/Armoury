//! The `/v2/_catalog` pages through reqwest with its own token exchange for `registry:catalog:*`:
//! oci-client 0.18 asks for a pull scope there (upstream issue #320).

use armoury_httpapi::models::FailureCode;
use oci_client::secrets::RegistryAuth;
use reqwest::{RequestBuilder, Response, StatusCode, Url, header::WWW_AUTHENTICATE};
use serde::Deserialize;

use super::{CatalogPage, Registry};
use crate::inventory::{Failure, providers::transport};

#[derive(Deserialize)]
struct CatalogAnswer {
    #[serde(default)]
    repositories: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    token: Option<String>,
    access_token: Option<String>,
}

impl Registry {
    /// One catalog page from `from`: None for the first, a repository name (`last=<name>`), or the
    /// path and query of the registry's own `rel="next"` link (it starts with `/`). Fails with
    /// `no_catalog` when the registry has or grants no catalog.
    pub async fn catalog(&mut self, from: Option<&str>, n: usize) -> Result<CatalogPage, Failure> {
        let url = self.catalog_url(from, n);
        let requested = path_and_query(&url);
        let (response, authenticated) = self.send_catalog(url).await?;
        let status = response.status();
        let link = match response.headers().get(reqwest::header::LINK) {
            None => Ok(None),
            Some(value) => value.to_str().map_err(|_| ()).and_then(next_link),
        };
        let body = response
            .text()
            .await
            .map_err(|error| transport("the registry", &error))?;
        if !status.is_success() {
            return Err(catalog_failure(status, &body, authenticated));
        }
        let answer: CatalogAnswer = serde_json::from_str(&body).map_err(|error| {
            invalid_response(&format!("the catalog is not the expected JSON: {error}"))
        })?;
        let repositories = answer.repositories.unwrap_or_default();
        let next = match link {
            Err(()) => return Err(invalid_response("the catalog's next link is not usable")),
            Ok(Some(next)) if next == requested => {
                return Err(invalid_response(
                    "the catalog's next link names the same page",
                ));
            }
            Ok(Some(next)) => Some(next),
            // A full page without a Link: continue after its last name until a page is short.
            Ok(None) if repositories.len() >= n => {
                let last = repositories.last().cloned();
                let named = from.filter(|from| !from.starts_with('/'));
                if last
                    .as_deref()
                    .zip(named)
                    .is_some_and(|(last, from)| last <= from)
                {
                    return Err(invalid_response(
                        "the catalog does not page past its last name",
                    ));
                }
                last
            }
            Ok(None) => None,
        };
        Ok(CatalogPage { repositories, next })
    }

    fn catalog_url(&self, from: Option<&str>, n: usize) -> Url {
        let mut url = self.base.clone();
        match from {
            Some(link) if link.starts_with('/') => {
                let (path, query) = link.split_once('?').unwrap_or((link, ""));
                url.set_path(path);
                url.set_query(Some(query).filter(|query| !query.is_empty()));
            }
            last => {
                url.set_path("/v2/_catalog");
                url.query_pairs_mut().append_pair("n", &n.to_string());
                if let Some(last) = last {
                    url.query_pairs_mut().append_pair("last", last);
                }
            }
        }
        url
    }

    /// The catalog request: anonymous first, then the challenge's Basic or Bearer
    /// (`registry:catalog:*`) answer; a token is kept for the next pages. True when the
    /// registry accepted credentials, so a later refusal means it grants no catalog.
    async fn send_catalog(&mut self, url: Url) -> Result<(Response, bool), Failure> {
        if let Some(token) = &self.catalog_token {
            let response = send(self.http.get(url.clone()).bearer_auth(token)).await?;
            if response.status() != StatusCode::UNAUTHORIZED {
                return Ok((response, true));
            }
            self.catalog_token = None;
        }
        let response = send(self.http.get(url.clone())).await?;
        if response.status() != StatusCode::UNAUTHORIZED {
            return Ok((response, false));
        }
        let challenge = response
            .headers()
            .get(WWW_AUTHENTICATE)
            .and_then(|value| value.to_str().ok())
            .map(Challenge::parse);
        match challenge {
            Some(Challenge::Bearer { realm, service }) => {
                let token = self.catalog_token_from(&realm, service.as_deref()).await?;
                let response = send(self.http.get(url).bearer_auth(&token)).await?;
                self.catalog_token = Some(token);
                // A registry that grants a token but no catalog right has no catalog for us.
                if matches!(
                    response.status(),
                    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
                ) {
                    return Err(no_catalog("the registry does not grant its catalog"));
                }
                Ok((response, true))
            }
            _ => match &self.auth {
                RegistryAuth::Basic(user, password) => {
                    let response =
                        send(self.http.get(url).basic_auth(user, Some(password))).await?;
                    if response.status() == StatusCode::UNAUTHORIZED {
                        return Err(unauthorized("the registry refused the credentials"));
                    }
                    Ok((response, true))
                }
                _ => Err(unauthorized("the registry needs credentials")),
            },
        }
    }

    async fn catalog_token_from(
        &self,
        realm: &str,
        service: Option<&str>,
    ) -> Result<String, Failure> {
        let realm = Url::parse(realm)
            .ok()
            .filter(|realm| matches!(realm.scheme(), "http" | "https"))
            .ok_or_else(|| {
                invalid_response("the registry named a token realm that is not a URL")
            })?;
        // NOTE: the Basic credentials go to the realm, so TLS to the registry needs TLS there too.
        if self.base.scheme() == "https" && realm.scheme() != "https" {
            return Err(invalid_response(
                "the registry named a token realm without TLS",
            ));
        }
        let mut query = vec![("scope", "registry:catalog:*")];
        if let Some(service) = service {
            query.push(("service", service));
        }
        let mut request = self.http.get(realm).query(&query);
        if let RegistryAuth::Basic(user, password) = &self.auth {
            request = request.basic_auth(user, Some(password));
        }
        let response = send(request).await?;
        let status = response.status();
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            // NOTE: GHCR refuses the catalog scope to anonymous callers; no credentials were refused.
            if matches!(self.auth, RegistryAuth::Anonymous) {
                return Err(no_catalog(
                    "the registry grants no catalog to anonymous callers",
                ));
            }
            return Err(unauthorized(
                "the registry's token service refused the credentials",
            ));
        }
        if !status.is_success() {
            return Err(Failure::new(
                FailureCode::ProviderError,
                format!("the registry's token service answered {status}"),
            ));
        }
        let answer: TokenAnswer = response.json().await.map_err(|_| {
            Failure::new(FailureCode::InvalidResponse, "the token answer is not JSON")
        })?;
        answer.token.or(answer.access_token).ok_or_else(|| {
            Failure::new(
                FailureCode::InvalidResponse,
                "the token answer has no token",
            )
        })
    }
}

async fn send(request: RequestBuilder) -> Result<Response, Failure> {
    request
        .send()
        .await
        .map_err(|error| transport("the registry", &error))
}

fn unauthorized(message: &str) -> Failure {
    Failure::new(FailureCode::Unauthorized, message)
}

fn no_catalog(message: &str) -> Failure {
    Failure::new(FailureCode::NoCatalog, message)
}

fn invalid_response(message: &str) -> Failure {
    Failure::new(FailureCode::InvalidResponse, message)
}

/// A catalog answer that is not a success: 404, 405, 501 or `UNSUPPORTED` means there is no
/// catalog, and so does 403 to accepted credentials.
fn catalog_failure(status: StatusCode, body: &str, authenticated: bool) -> Failure {
    let absent = matches!(
        status,
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_IMPLEMENTED
    ) || body.contains("\"UNSUPPORTED\"");
    if absent {
        return no_catalog("the registry has no catalog endpoint");
    }
    if status == StatusCode::FORBIDDEN && authenticated {
        return no_catalog("the registry does not grant its catalog");
    }
    let code = match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => FailureCode::Unauthorized,
        _ => FailureCode::ProviderError,
    };
    Failure::new(
        code,
        format!("the catalog answered {status}: {}", body.trim()),
    )
}

/// A `WWW-Authenticate` challenge: Bearer with its realm and service, or anything else.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Challenge {
    Bearer {
        realm: String,
        service: Option<String>,
    },
    Other,
}

impl Challenge {
    pub(super) fn parse(header: &str) -> Self {
        let Some((scheme, params)) = header.trim().split_once(' ') else {
            return Self::Other;
        };
        if !scheme.eq_ignore_ascii_case("bearer") {
            return Self::Other;
        }
        let param = |name: &str| {
            params.split(',').find_map(|pair| {
                let (key, value) = pair.trim().split_once('=')?;
                key.trim()
                    .eq_ignore_ascii_case(name)
                    .then(|| value.trim().trim_matches('"').to_owned())
            })
        };
        match param("realm") {
            Some(realm) => Self::Bearer {
                realm,
                service: param("service"),
            },
            None => Self::Other,
        }
    }
}

/// The path and query of the `rel="next"` link in a `Link` header; None without one, and an
/// error when it has one that is not a catalog path.
pub(super) fn next_link(header: &str) -> Result<Option<String>, ()> {
    let Some(link) = header.split(',').find(|link| {
        link.split(';').skip(1).any(|param| {
            param.trim().split_once('=').is_some_and(|(key, value)| {
                key.trim().eq_ignore_ascii_case("rel")
                    && value.trim().trim_matches('"').eq_ignore_ascii_case("next")
            })
        })
    }) else {
        return Ok(None);
    };
    let target = link.split(';').next().unwrap_or_default().trim();
    let target = target
        .strip_prefix('<')
        .and_then(|target| target.strip_suffix('>'))
        .ok_or(())?;
    // Only the path and query are followed: the next page comes from the same registry.
    let url = Url::parse("http://registry.invalid/v2/_catalog")
        .and_then(|base| base.join(target))
        .map_err(|_| ())?;
    if !url.path().starts_with("/v2/") {
        return Err(());
    }
    Ok(Some(path_and_query(&url)))
}

fn path_and_query(url: &Url) -> String {
    match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    }
}

#[cfg(test)]
mod tests;
