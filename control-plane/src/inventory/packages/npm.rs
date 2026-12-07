//! npm feeds: names and scopes, the abbreviated packument per name, and scope search pages.

use std::collections::BTreeMap;

use armoury_httpapi::models::FailureCode;
use base64::Engine;
use reqwest::Url;
use serde::Deserialize;

use super::{Feed, Located, archive::Format, following, invalid, name_page};
use crate::inventory::{
    Failure,
    connector::Item,
    discovery::{Cursor, Page},
};

/// The abbreviated packument: what an install needs of each version.
const PACKUMENT: &str = "application/vnd.npm.install-v1+json; q=1.0, application/json; q=0.8";
/// Search results per page (the npm registry's largest).
const SEARCH_PAGE: usize = 250;
/// The longest npm package name.
const NAME_LIMIT: usize = 214;

/// `name` and `versions` are required: a 200 answer without them is no packument.
#[derive(Deserialize)]
struct Packument {
    name: String,
    #[serde(default, rename = "dist-tags")]
    dist_tags: BTreeMap<String, String>,
    versions: BTreeMap<String, Manifest>,
}

#[derive(Deserialize)]
struct Manifest {
    dist: Dist,
}

#[derive(Deserialize)]
struct Dist {
    tarball: String,
    #[serde(default)]
    shasum: Option<String>,
    #[serde(default)]
    integrity: Option<String>,
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    objects: Vec<Found>,
    #[serde(default)]
    total: usize,
}

#[derive(Deserialize)]
struct Found {
    package: Named,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// A package name (`left-pad`, `@team/app`) or a scope (`@team/`).
pub fn entry(text: &str) -> bool {
    match text.strip_prefix('@') {
        Some(scoped) => match scoped.split_once('/') {
            Some((scope, "")) => part(scope),
            Some((scope, name)) => part(scope) && part(name) && text.len() <= NAME_LIMIT,
            None => false,
        },
        None => part(text) && text.len() <= NAME_LIMIT,
    }
}

/// One part of a name: URL-safe characters, not first `.` or `_`.
fn part(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with(['.', '_'])
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'))
}

/// The packument path: a scoped name keeps its `@` and encodes its `/`.
fn packument_path(name: &str) -> String {
    name.replace('/', "%2F")
}

/// The feed checksum of a version: `integrity` sha512 as hex, else the sha1 `shasum`.
fn digest(dist: &Dist) -> Option<String> {
    let sha512 = dist.integrity.as_deref().and_then(|integrity| {
        integrity
            .split_whitespace()
            .find_map(|hash| hash.strip_prefix("sha512-"))
            .and_then(|encoded| {
                base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .ok()
            })
            .filter(|bytes| bytes.len() == 64)
    });
    if let Some(bytes) = sha512 {
        return Some(format!("sha512:{}", hex::encode(bytes)));
    }
    let sha1 = dist.shasum.as_deref()?.to_ascii_lowercase();
    (sha1.len() == 40 && sha1.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("sha1:{sha1}"))
}

/// Every version with a checksum, and the dist-tags that point at it.
fn items(name: &str, packument: &Packument) -> Vec<Item> {
    packument
        .versions
        .iter()
        .filter_map(|(version, manifest)| {
            // NOTE: an empty or NUL version would fail the database CHECK, and so the whole run.
            let usable = !version.is_empty() && !version.contains('\0');
            let Some(digest) = digest(&manifest.dist).filter(|_| usable) else {
                tracing::warn!(
                    package = name,
                    version,
                    "an npm version has no sha512 or sha1 checksum, or no usable name; not recorded"
                );
                return None;
            };
            let tags = packument
                .dist_tags
                .iter()
                .filter(|(_, tagged)| *tagged == version)
                .map(|(tag, _)| tag.clone())
                .collect();
            Some(Item {
                digest,
                tags,
                version: Some(version.clone()),
                media_type: None,
            })
        })
        .collect()
}

/// The valid names of a search page inside `scope` (`@team/`), and the next `from` while more
/// exist; without a `total` a full page means there may be more.
fn scope_page(
    scope: &str,
    from: usize,
    size: usize,
    search: Search,
) -> (Vec<String>, Option<usize>) {
    let read = search.objects.len();
    let names = search
        .objects
        .into_iter()
        .map(|found| found.package.name)
        .filter(|name| name.starts_with(scope) && name.len() > scope.len() && entry(name))
        .collect();
    let more = if search.total == 0 {
        read >= size
    } else {
        from + read < search.total
    };
    let next = (read > 0 && more).then_some(from + read);
    (names, next)
}

pub struct Npm {
    feed: Feed,
}

impl Npm {
    pub fn new(feed: Feed) -> Self {
        Self { feed }
    }

    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    async fn packument(&self, name: &str) -> Result<(Packument, Url), Failure> {
        let url = self.feed.at(&packument_path(name));
        let (body, _, url) = self.feed.read(url, PACKUMENT).await?;
        let what = format!("the packument of {name}");
        let packument: Packument =
            serde_json::from_str(&body).map_err(|error| invalid(&what, error))?;
        if packument.name != name {
            return Err(invalid(
                &what,
                format!("it names the package {:?}", packument.name),
            ));
        }
        Ok((packument, url))
    }

    /// One search page of `scope` from `from`; a feed without search cannot list a scope.
    async fn search(&self, scope: &str, from: usize, size: usize) -> Result<Search, Failure> {
        let mut url = self.feed.at("-/v1/search");
        let text = format!(
            "scope:{}",
            scope.trim_start_matches('@').trim_end_matches('/')
        );
        url.query_pairs_mut()
            .append_pair("text", &text)
            .append_pair("size", &size.to_string())
            .append_pair("from", &from.to_string());
        let body = match self.feed.read(url, "application/json").await {
            Ok((body, _, _)) => body,
            Err(failure) if failure.code == FailureCode::NotFound => {
                return Err(Failure::new(
                    FailureCode::NoCatalog,
                    format!(
                        "the feed has no search, so it cannot list {scope}; list its package names instead"
                    ),
                ));
            }
            Err(failure) => return Err(failure),
        };
        serde_json::from_str(&body).map_err(|error| invalid("the search answer", error))
    }

    /// The first name answers, and the first scope's search works.
    pub async fn test(&self, entries: &[String]) -> Result<(), Failure> {
        if let Some(name) = entries.iter().find(|entry| !entry.ends_with('/')) {
            self.packument(name).await?;
        }
        if let Some(scope) = entries.iter().find(|entry| entry.ends_with('/')) {
            self.search(scope, 0, 1).await?;
        }
        Ok(())
    }

    /// A name is one page; a scope reads its search pages.
    pub async fn next_page(&self, entries: &[String], cursor: &Cursor) -> Result<Page, Failure> {
        let Some(scope) = entries
            .get(cursor.entry)
            .filter(|entry| entry.ends_with('/'))
        else {
            return Ok(name_page(entries, cursor));
        };
        let from = cursor
            .after
            .as_deref()
            .and_then(|after| after.parse().ok())
            .unwrap_or(0);
        let search = self.search(scope, from, SEARCH_PAGE).await?;
        let (names, next) = scope_page(scope, from, SEARCH_PAGE, search);
        Ok(Page {
            repositories: names,
            next: match next {
                Some(from) => Some(Cursor {
                    entry: cursor.entry,
                    after: Some(from.to_string()),
                    ..Cursor::default()
                }),
                None => following(entries, cursor.entry),
            },
            listed: false,
        })
    }

    /// The versions of `name`; None when the feed does not have it.
    pub async fn items(&self, name: &str) -> Result<Option<Vec<Item>>, Failure> {
        match self.packument(name).await {
            Ok((packument, _)) => Ok(Some(items(name, &packument))),
            Err(failure) if failure.code == FailureCode::NotFound => Ok(None),
            Err(failure) => Err(failure),
        }
    }

    /// The tarball of `version`, while its checksum is still `digest`.
    pub async fn locate(
        &self,
        name: &str,
        version: &str,
        digest_text: &str,
    ) -> Result<Located, Failure> {
        let (packument, at) = self.packument(name).await?;
        let dist = packument
            .versions
            .get(version)
            .map(|manifest| &manifest.dist)
            .filter(|dist| digest(dist).as_deref() == Some(digest_text))
            .ok_or_else(|| {
                Failure::new(
                    FailureCode::NotFound,
                    format!("the feed no longer has {name} {version} with this checksum"),
                )
            })?;
        let url = at
            .join(&dist.tarball)
            .map_err(|error| invalid("the tarball URL", error))?;
        Ok(Located {
            url,
            format: Format::TarGz,
        })
    }
}

#[cfg(test)]
mod tests;
