//! Maven repositories: `groupId:artifactId` entries, or a `groupId` read from the directory
//! listing; versions from `maven-metadata.xml`; each version's `.jar.sha1`, else `.pom.sha1`.

use armoury_httpapi::models::FailureCode;
use reqwest::Url;

use super::{
    Feed, Located,
    archive::Format,
    following, html, invalid,
    measure::{BUDGET, Known, measured},
    name_page, path_segment,
};
use crate::inventory::{
    Failure,
    connector::Item,
    discovery::{Cursor, Page},
};

const METADATA: &str = "maven-metadata.xml";
const LISTING: &str = "text/html";
const NAME_LIMIT: usize = 255;

/// `groupId:artifactId`, or a `groupId` alone for every artifact the repository lists in it.
pub fn entry(text: &str) -> bool {
    if text.len() > NAME_LIMIT {
        return false;
    }
    match text.split_once(':') {
        Some((group, artifact)) => group_id(group) && artifact_id(artifact),
        None => group_id(text),
    }
}

/// Dot-separated parts of letters, digits, `-` and `_`.
fn group_id(text: &str) -> bool {
    text.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

/// Letters, digits, `-`, `_` and `.`, not first `.`.
fn artifact_id(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('.')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// The versions in a `maven-metadata.xml`, read by text search: `-SNAPSHOT` and versions that are
/// no path segment are left out. Err when the body is no metadata.
pub fn versions(xml: &str) -> Result<Vec<String>, String> {
    if !xml.contains("<metadata") {
        return Err("it has no <metadata> element".to_owned());
    }
    let Some(listed) = between(xml, "<versions>", "</versions>") else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    let mut rest = listed;
    while let Some(version) = between(rest, "<version>", "</version>") {
        let end = rest.find("</version>").map_or(rest.len(), |at| at + 10);
        rest = &rest[end..];
        let version = version.trim();
        if version.ends_with("-SNAPSHOT") {
            continue;
        }
        if !path_segment(version) {
            tracing::warn!(
                version,
                "a Maven version is no URL path segment; not recorded"
            );
            continue;
        }
        found.push(version.to_owned());
    }
    Ok(found)
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(&text[start..end])
}

/// The hex of a `.sha1` file (`<hex>` or `<hex>  <file name>`); None when it is no SHA-1.
pub fn sha1(body: &str) -> Option<String> {
    let hex = body.split_whitespace().next()?.to_ascii_lowercase();
    (hex.len() == 40 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(hex)
}

/// The artifact folders a group listing links to: direct children of `listing`, by name.
pub fn children(body: &str, listing: &Url) -> Vec<String> {
    let mut names: Vec<String> = html::anchors(body)
        .into_iter()
        .filter_map(|(href, _)| {
            let child = listing.join(&href).ok()?;
            let elsewhere = child.origin() != listing.origin();
            if elsewhere || child.query().is_some() || child.fragment().is_some() {
                return None;
            }
            let name = child
                .path()
                .strip_prefix(listing.path())?
                .strip_suffix('/')?;
            artifact_id(name).then(|| name.to_owned())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

pub struct Maven {
    feed: Feed,
}

impl Maven {
    pub fn new(feed: Feed) -> Self {
        Self { feed }
    }

    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// `<group as folders>/<artifact>/<rest>`.
    fn at(&self, group: &str, artifact: &str, rest: &str) -> Url {
        self.feed
            .at(&format!("{}/{artifact}/{rest}", group.replace('.', "/")))
    }

    /// The versions of `group:artifact`.
    async fn metadata(&self, group: &str, artifact: &str) -> Result<Vec<String>, Failure> {
        let (body, _, _) = self
            .feed
            .read(
                self.at(group, artifact, METADATA),
                "application/xml, text/xml",
            )
            .await?;
        versions(&body).map_err(|error| invalid(&format!("the {METADATA} of {artifact}"), error))
    }

    /// The artifact folders of `group`; a repository without a listing cannot list a group, and a
    /// page without a folder link (a sign-in page, say) is no listing.
    async fn listing(&self, group: &str) -> Result<Vec<String>, Failure> {
        let url = self.feed.at(&format!("{}/", group.replace('.', "/")));
        let no_listing = || {
            Failure::new(
                FailureCode::NoCatalog,
                format!(
                    "the repository has no folder listing of {group}; list its artifacts as {group}:<artifactId> instead"
                ),
            )
        };
        let (body, content_type, url) = match self.feed.read(url, LISTING).await {
            Ok(read) => read,
            Err(failure) if failure.code == FailureCode::NotFound => return Err(no_listing()),
            Err(failure) => return Err(failure),
        };
        if !content_type.to_ascii_lowercase().starts_with(LISTING) {
            return Err(no_listing());
        }
        let folders = children(&body, &url);
        if folders.is_empty() {
            return Err(no_listing());
        }
        Ok(folders)
    }

    /// The first artifact's metadata answers, and the first group's listing.
    pub async fn test(&self, entries: &[String]) -> Result<(), Failure> {
        if let Some((group, artifact)) = entries.iter().find_map(|entry| entry.split_once(':')) {
            self.metadata(group, artifact).await?;
        }
        if let Some(group) = entries.iter().find(|entry| !entry.contains(':')) {
            self.listing(group).await?;
        }
        Ok(())
    }

    /// An artifact is one page; a group is the page of its listed folders.
    pub async fn next_page(&self, entries: &[String], cursor: &Cursor) -> Result<Page, Failure> {
        let Some(group) = entries
            .get(cursor.entry)
            .filter(|entry| !entry.contains(':'))
        else {
            return Ok(name_page(entries, cursor));
        };
        let artifacts = self.listing(group).await?;
        Ok(Page {
            repositories: artifacts
                .into_iter()
                .map(|artifact| format!("{group}:{artifact}"))
                .collect(),
            next: following(entries, cursor.entry),
            listed: false,
        })
    }

    /// The release versions of `group:artifact`; None when it has no metadata (a group listing's
    /// sub-group folder, or an artifact the repository does not have).
    pub async fn items(&self, name: &str, known: &Known) -> Result<Option<Vec<Item>>, Failure> {
        let Some((group, artifact)) = name.split_once(':') else {
            return Ok(None);
        };
        let versions = match self.metadata(group, artifact).await {
            Ok(versions) => versions,
            Err(failure) if failure.code == FailureCode::NotFound => return Ok(None),
            Err(failure) => return Err(failure),
        };
        let items = measured(name, versions, known, BUDGET, |version| async move {
            let found = self.checksum(group, artifact, &version).await?;
            if found.is_none() {
                tracing::warn!(
                    package = name,
                    version,
                    "a Maven version has no .jar.sha1 or .pom.sha1; not recorded"
                );
            }
            Ok(found.map(|(digest, _)| digest))
        })
        .await?;
        Ok(Some(items))
    }

    /// The version's `sha1:` digest and its file: the JAR's checksum, else the POM's.
    async fn checksum(
        &self,
        group: &str,
        artifact: &str,
        version: &str,
    ) -> Result<Option<(String, Located)>, Failure> {
        for (extension, format) in [("jar", Format::Jar), ("pom", Format::Pom)] {
            let file = format!("{version}/{artifact}-{version}.{extension}");
            let url = self.at(group, artifact, &format!("{file}.sha1"));
            let body = match self.feed.read(url, "text/plain, */*").await {
                Ok((body, _, _)) => body,
                Err(failure) if failure.code == FailureCode::NotFound => continue,
                Err(failure) => return Err(failure),
            };
            // A bad checksum file stays so on every run: leave the version out, not the package.
            let Some(hex) = sha1(&body) else {
                tracing::warn!(
                    file,
                    "a Maven .sha1 file holds no SHA-1; the version is skipped"
                );
                return Ok(None);
            };
            let located = Located {
                url: self.at(group, artifact, &file),
                format,
            };
            return Ok(Some((format!("sha1:{hex}"), located)));
        }
        Ok(None)
    }

    /// The JAR or POM of `version`, while its checksum is still `digest`.
    pub async fn locate(
        &self,
        name: &str,
        version: &str,
        digest: &str,
    ) -> Result<Located, Failure> {
        let gone = || {
            Failure::new(
                FailureCode::NotFound,
                format!("the repository no longer has {name} {version} with this checksum"),
            )
        };
        let (group, artifact) = name.split_once(':').ok_or_else(gone)?;
        match self.checksum(group, artifact, version).await? {
            Some((found, located)) if found == digest => Ok(located),
            _ => Err(gone()),
        }
    }
}

#[cfg(test)]
mod tests;
