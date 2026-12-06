//! Connection input checks at the trust boundary: the kind, the URL, the provider, the mode and the
//! credentials.

use armoury_httpapi::models::{self, AuthType, ConnectionKind, DiscoveryMode};
use reqwest::Url;

use super::{Credentials, Target, packages, providers::ProviderTarget};

/// At most this many repository-list entries per connection.
pub const MAX_REPOSITORIES: usize = 1000;

/// The credentials of a save: new ones, or the stored ones kept (a body without credentials).
#[derive(Debug, PartialEq, Eq)]
pub enum Supplied {
    New(Credentials),
    Keep,
}

/// The checked target of `input`, or the reason for a 400.
pub fn target(input: &models::ConnectionInput) -> Result<Target, String> {
    let url = Url::parse(input.url.trim()).map_err(|_| "the URL is not valid".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("the URL must be http or https with a host".to_owned());
    }
    // NOTE: credentials in the URL would reach the row, its history and the ledger.
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must not hold credentials".to_owned());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("the URL must not have a query or a fragment".to_owned());
    }
    let kind = input.kind.unwrap_or(ConnectionKind::Registry);
    let repositories = input.repositories.clone().unwrap_or_default();
    if kind != ConnectionKind::Registry {
        if repositories.is_empty() || repositories.len() > MAX_REPOSITORIES {
            return Err(format!(
                "a package feed needs 1 to {MAX_REPOSITORIES} package entries"
            ));
        }
        let repositories =
            packages::check(kind, input.discovery_mode, input.auth_type, &repositories)?;
        // A feed URL may have a path: a mirror serves a feed under its repository's path.
        return Ok(Target {
            kind,
            url,
            auth_type: input.auth_type,
            mode: input.discovery_mode,
            provider: None,
            repositories,
        });
    }
    let provider = ProviderTarget::detect(&url);
    let has_path = !url.path().trim_matches('/').is_empty();
    let provider_path = matches!(
        provider,
        Some(ProviderTarget::ArtifactRegistry { .. } | ProviderTarget::DockerHub { .. })
    );
    if has_path && !provider_path {
        return Err("the URL names a registry; repositories go in the repository list".to_owned());
    }
    match &provider {
        Some(provider) if !provider.admits(input.auth_type) => {
            return Err(format!(
                "{} needs another auth type than {}",
                provider.provider(),
                input.auth_type
            ));
        }
        None if matches!(input.auth_type, AuthType::Aws | AuthType::Google) => {
            return Err(format!(
                "auth type {} needs an ECR or Artifact Registry URL",
                input.auth_type
            ));
        }
        None if input.discovery_mode == DiscoveryMode::Provider => {
            return Err(
                "the provider mode needs an ECR, Artifact Registry or Docker Hub URL".to_owned(),
            );
        }
        _ => {}
    }
    if input.discovery_mode == DiscoveryMode::RepositoryList {
        if repositories.is_empty() || repositories.len() > MAX_REPOSITORIES {
            return Err(format!(
                "the repository list needs 1 to {MAX_REPOSITORIES} entries"
            ));
        }
        if let Some(bad) = repositories.iter().find(|entry| !list_entry(entry)) {
            return Err(format!("{bad:?} is not a repository name or prefix"));
        }
    } else if !repositories.is_empty() {
        return Err("only the repository-list mode takes repositories".to_owned());
    }
    Ok(Target {
        kind,
        url,
        auth_type: input.auth_type,
        mode: input.discovery_mode,
        provider,
        repositories,
    })
}

/// The credentials of `input` for its auth type; only the fields of that type are kept.
pub fn credentials(input: &models::ConnectionInput) -> Result<Supplied, String> {
    let given = input.credentials.as_ref();
    let text = |pick: fn(&models::Credentials) -> &Option<String>| {
        given
            .and_then(|credentials| pick(credentials).clone())
            .filter(|value| !value.is_empty())
    };
    let kept = match input.auth_type {
        AuthType::Anonymous => return Ok(Supplied::New(Credentials::default())),
        AuthType::Basic => Credentials {
            username: text(|c| &c.username),
            password: text(|c| &c.password),
            ..Credentials::default()
        },
        AuthType::Aws => Credentials {
            access_key_id: text(|c| &c.access_key_id),
            secret_access_key: text(|c| &c.secret_access_key),
            ..Credentials::default()
        },
        AuthType::Google => Credentials {
            service_account_key: text(|c| &c.service_account_key),
            ..Credentials::default()
        },
    };
    if kept == Credentials::default() {
        return Ok(Supplied::Keep);
    }
    let complete = match input.auth_type {
        AuthType::Basic => kept.username.is_some() && kept.password.is_some(),
        AuthType::Aws => kept.access_key_id.is_some() && kept.secret_access_key.is_some(),
        _ => kept
            .service_account_key
            .as_deref()
            .is_some_and(service_account_key),
    };
    if !complete {
        return Err(format!(
            "the {} credentials are not complete",
            input.auth_type
        ));
    }
    Ok(Supplied::New(kept))
}

/// A JSON key file with the two fields the JWT grant reads.
fn service_account_key(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|key| key["client_email"].is_string() && key["private_key"].is_string())
}

/// A repository name, or a prefix that ends with `/`.
fn list_entry(entry: &str) -> bool {
    repository_name(entry.strip_suffix('/').unwrap_or(entry))
}

/// An OCI repository name: `/`-separated components of lower-case letters and digits, joined
/// inside a component by `.`, `_`, `__` or a run of `-` (distribution spec).
pub fn repository_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 255 && name.split('/').all(component)
}

fn component(part: &str) -> bool {
    let bytes = part.as_bytes();
    let alnum = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if !bytes.first().is_some_and(alnum) || !bytes.last().is_some_and(alnum) {
        return false;
    }
    let mut separator = String::new();
    for byte in bytes {
        if alnum(byte) {
            if !matches!(separator.as_str(), "" | "." | "_" | "__")
                && !separator.bytes().all(|b| b == b'-')
            {
                return false;
            }
            separator.clear();
        } else if matches!(byte, b'.' | b'_' | b'-') {
            separator.push(char::from(*byte));
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
