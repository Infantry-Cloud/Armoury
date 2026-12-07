//! PyPI feeds: project names, the simple index page per project (PEP 691 JSON, else PEP 503 HTML)
//! and the one file per version: the first wheel by file name, else the first sdist.

use std::collections::BTreeMap;

use armoury_httpapi::models::FailureCode;
use reqwest::Url;
use serde::Deserialize;

use super::{Feed, Located, archive::Format, html, invalid, name_page};
use crate::inventory::{
    Failure,
    connector::Item,
    discovery::{Cursor, Page},
};

const SIMPLE: &str = "application/vnd.pypi.simple.v1+json, text/html;q=0.1";
const JSON_TYPE: &str = "application/vnd.pypi.simple.v1+json";
const HTML_TYPES: [&str; 2] = ["text/html", "application/vnd.pypi.simple.v1+html"];
const NAME_LIMIT: usize = 255;

/// One file of a project page; `url` is resolved against the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub filename: String,
    pub url: Url,
    pub sha256: Option<String>,
}

/// PEP 691: `meta.api-version` and `files` are required, so a JSON error is no project page.
#[derive(Deserialize)]
struct JsonPage {
    #[serde(rename = "meta")]
    _meta: Meta,
    files: Vec<JsonFile>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "api-version")]
    _api_version: String,
}

#[derive(Deserialize)]
struct JsonFile {
    filename: String,
    url: String,
    #[serde(default)]
    hashes: BTreeMap<String, String>,
}

/// A project name (PEP 508): letters and digits, inside also `.`, `_` and `-`.
pub fn entry(text: &str) -> bool {
    let bytes = text.as_bytes();
    let alnum = |byte: &u8| byte.is_ascii_alphanumeric();
    text.len() <= NAME_LIMIT
        && bytes.first().is_some_and(alnum)
        && bytes.last().is_some_and(alnum)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// The PEP 503 normalised name: lower case, each run of `-`, `_` and `.` one `-`.
pub fn normalise(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for character in name.chars() {
        if matches!(character, '-' | '_' | '.') {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.push(character.to_ascii_lowercase());
        }
    }
    out
}

/// The files of a project page in either format; any other content type (a login page served
/// as something else, a JSON error) is an invalid answer, not a project without files.
pub fn files(body: &str, content_type: &str, page: &Url) -> Result<Vec<File>, Failure> {
    let media = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if media == JSON_TYPE {
        let parsed: JsonPage =
            serde_json::from_str(body).map_err(|error| invalid("the project page", error))?;
        return Ok(parsed
            .files
            .into_iter()
            .filter_map(|file| {
                let url = page.join(&file.url).ok()?;
                Some(File {
                    filename: file.filename,
                    sha256: file
                        .hashes
                        .get("sha256")
                        .map(|hex| hex.to_ascii_lowercase()),
                    url,
                })
            })
            .collect());
    }
    if !HTML_TYPES.contains(&media.as_str()) {
        return Err(invalid(
            "the project page",
            format!("its content type {content_type:?} is not a simple index page"),
        ));
    }
    Ok(html::anchors(body)
        .into_iter()
        .filter_map(|(href, text)| {
            let mut url = page.join(&href).ok()?;
            let sha256 = url
                .fragment()
                .and_then(|fragment| fragment.strip_prefix("sha256="))
                .map(str::to_ascii_lowercase);
            url.set_fragment(None);
            Some(File {
                filename: text,
                url,
                sha256,
            })
        })
        .collect())
}

/// The version that `filename` holds of the project `normalised`, and its format; None for a
/// file of another kind (egg, exe, bz2) or name.
pub fn version(filename: &str, normalised: &str) -> Option<(String, Format)> {
    let (stem, format, wheel) = if let Some(stem) = filename.strip_suffix(".whl") {
        (stem, Format::Zip, true)
    } else if let Some(stem) = filename.strip_suffix(".tar.gz") {
        (stem, Format::TarGz, false)
    } else {
        let stem = filename.strip_suffix(".zip")?;
        (stem, Format::Zip, false)
    };
    let (_, rest) = stem
        .match_indices('-')
        .map(|(at, _)| stem.split_at(at))
        .find(|(name, _)| normalise(name) == normalised)?;
    let rest = rest.get(1..)?;
    let version = if wheel { rest.split('-').next()? } else { rest };
    (!version.is_empty()).then(|| (version.to_owned(), format))
}

/// Per version, the file to record: the first wheel by name, else the first sdist; a file
/// without a sha256 is never chosen.
pub fn choose(files: &[File], project: &str) -> BTreeMap<String, File> {
    let normalised = normalise(project);
    let mut sorted: Vec<&File> = files.iter().collect();
    sorted.sort_by(|a, b| a.filename.cmp(&b.filename));
    let mut chosen: BTreeMap<String, (bool, File)> = BTreeMap::new();
    for file in sorted {
        let Some((version, _)) = version(&file.filename, &normalised) else {
            continue;
        };
        if !file.sha256.as_deref().is_some_and(sha256_hex) {
            tracing::warn!(
                project,
                file = file.filename,
                "a PyPI file has no sha256 of 64 hex characters; not recorded"
            );
            continue;
        }
        let wheel = file.filename.ends_with(".whl");
        match chosen.get(&version) {
            Some((true, _)) => {}
            Some((false, _)) if !wheel => {}
            _ => {
                chosen.insert(version, (wheel, file.clone()));
            }
        }
    }
    chosen
        .into_iter()
        .map(|(version, (_, file))| (version, file))
        .collect()
}

fn sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub struct Pypi {
    feed: Feed,
}

impl Pypi {
    pub fn new(feed: Feed) -> Self {
        Self { feed }
    }

    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    async fn page(&self, project: &str) -> Result<Vec<File>, Failure> {
        let url = self.feed.at(&format!("{}/", normalise(project)));
        let (body, content_type, url) = self.feed.read(url, SIMPLE).await?;
        files(&body, &content_type, &url)
    }

    /// The first project's page answers.
    pub async fn test(&self, entries: &[String]) -> Result<(), Failure> {
        match entries.first() {
            Some(project) => self.page(project).await.map(|_| ()),
            None => Ok(()),
        }
    }

    pub fn next_page(entries: &[String], cursor: &Cursor) -> Page {
        name_page(entries, cursor)
    }

    /// The versions of `project`; None when the index does not have it.
    pub async fn items(&self, project: &str) -> Result<Option<Vec<Item>>, Failure> {
        let files = match self.page(project).await {
            Ok(files) => files,
            Err(failure) if failure.code == FailureCode::NotFound => return Ok(None),
            Err(failure) => return Err(failure),
        };
        Ok(Some(
            choose(&files, project)
                .into_iter()
                .filter_map(|(version, file)| {
                    Some(Item {
                        digest: format!("sha256:{}", file.sha256?),
                        tags: Vec::new(),
                        version: Some(version),
                        media_type: None,
                    })
                })
                .collect(),
        ))
    }

    /// The file of `project` whose checksum is `digest`.
    pub async fn locate(&self, project: &str, digest: &str) -> Result<Located, Failure> {
        let normalised = normalise(project);
        self.page(project)
            .await?
            .into_iter()
            .filter(|file| {
                file.sha256
                    .as_deref()
                    .map(|hex| format!("sha256:{hex}"))
                    .as_deref()
                    == Some(digest)
            })
            .find_map(|file| {
                let (_, format) = version(&file.filename, &normalised)?;
                Some(Located {
                    url: file.url,
                    format,
                })
            })
            .ok_or_else(|| {
                Failure::new(
                    FailureCode::NotFound,
                    format!("the index no longer has a file of {project} with this checksum"),
                )
            })
    }
}

#[cfg(test)]
mod tests;
