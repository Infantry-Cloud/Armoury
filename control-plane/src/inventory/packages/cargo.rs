//! Cargo sparse registries: `config.json` (its `dl`), the index file per crate (one JSON line per
//! version, yanked versions kept) with each version's `cksum`; the `.crate` is a tar.gz.

use armoury_httpapi::models::FailureCode;
use reqwest::Url;
use serde::Deserialize;

use super::{Feed, Located, Published, archive::Format, invalid, name_page, path_segment};
use crate::inventory::{
    Failure,
    connector::Item,
    discovery::{Cursor, Page},
};

const CONFIG: &str = "config.json";
const NAME_LIMIT: usize = 64;
const MARKERS: [&str; 5] = [
    "{crate}",
    "{version}",
    "{prefix}",
    "{lowerprefix}",
    "{sha256-checksum}",
];

#[derive(Deserialize)]
struct Config {
    dl: String,
}

/// One index line: what Armoury reads of a published version.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub vers: String,
    pub cksum: String,
}

/// A crate name: an ASCII letter, then letters, digits, `-` and `_`.
pub fn entry(text: &str) -> bool {
    text.len() <= NAME_LIMIT
        && text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// The index folder of a crate: `1`, `2`, `3/<first>`, else `<1-2>/<3-4>`, in the name's case.
pub fn prefix(name: &str) -> String {
    match name.len() {
        0..=2 => name.len().to_string(),
        3 => format!("3/{}", &name[..1]),
        _ => format!("{}/{}", &name[..2], &name[2..4]),
    }
}

/// The index file path of a crate (lower case).
pub fn index_path(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    format!("{}/{lower}", prefix(&lower))
}

/// The `.crate` URL text from `dl`: its markers filled, else `/{crate}/{version}/download` added.
pub fn download(dl: &str, line: &Line) -> String {
    if !MARKERS.iter().any(|marker| dl.contains(marker)) {
        return format!(
            "{}/{}/{}/download",
            dl.trim_end_matches('/'),
            line.name,
            line.vers
        );
    }
    let prefix = prefix(&line.name);
    dl.replace("{crate}", &line.name)
        .replace("{version}", &line.vers)
        .replace("{lowerprefix}", &prefix.to_ascii_lowercase())
        .replace("{prefix}", &prefix)
        .replace("{sha256-checksum}", &line.cksum)
}

/// The lines of the index file of `name`; any line that is not a version of it is an invalid answer.
pub fn lines(body: &str, name: &str) -> Result<Vec<Line>, Failure> {
    let what = format!("the index file of {name}");
    body.lines()
        .filter(|text| !text.trim().is_empty())
        .map(|text| {
            let line: Line = serde_json::from_str(text).map_err(|error| invalid(&what, error))?;
            let checksum = line.cksum.len() == 64
                && line
                    .cksum
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            if !line.name.eq_ignore_ascii_case(name) || !checksum || !path_segment(&line.vers) {
                return Err(invalid(
                    &what,
                    format!("a line is not a version of it with a sha256 cksum: {text:.200}"),
                ));
            }
            Ok(line)
        })
        .collect()
}

pub struct Cargo {
    feed: Feed,
}

impl Cargo {
    pub fn new(feed: Feed) -> Self {
        Self { feed }
    }

    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// The `dl` template and the URL it was read from (a relative `dl` resolves there).
    async fn config(&self) -> Result<(String, Url), Failure> {
        let (body, _, url) = self
            .feed
            .read(self.feed.at(CONFIG), "application/json")
            .await?;
        let config: Config =
            serde_json::from_str(&body).map_err(|error| invalid("the config.json", error))?;
        Ok((config.dl, url))
    }

    async fn index(&self, name: &str) -> Result<Vec<Line>, Failure> {
        let (body, _, _) = self
            .feed
            .read(self.feed.at(&index_path(name)), "*/*")
            .await?;
        lines(&body, name)
    }

    /// `config.json` answers, and the first crate's index file.
    pub async fn test(&self, entries: &[String]) -> Result<(), Failure> {
        self.config().await?;
        match entries.first() {
            Some(name) => self.index(name).await.map(|_| ()),
            None => Ok(()),
        }
    }

    pub fn next_page(entries: &[String], cursor: &Cursor) -> Page {
        name_page(entries, cursor)
    }

    /// The crate version as Syft names a crates.io crate: `rust-crate`, `pkg:cargo/<name>@<version>`.
    pub fn published(name: &str, version: &str) -> Published {
        Published::new("cargo", "rust-crate", name, version)
    }

    /// Every indexed version of `name`; None when the index does not have it.
    pub async fn items(&self, name: &str) -> Result<Option<Vec<Item>>, Failure> {
        let lines = match self.index(name).await {
            Ok(lines) => lines,
            Err(failure) if failure.code == FailureCode::NotFound => return Ok(None),
            Err(failure) => return Err(failure),
        };
        Ok(Some(
            lines
                .into_iter()
                .map(|line| Item {
                    digest: format!("sha256:{}", line.cksum),
                    tags: Vec::new(),
                    version: Some(line.vers),
                    media_type: None,
                })
                .collect(),
        ))
    }

    /// The `.crate` of `version`, while its checksum is still `digest`, and the crate it publishes
    /// (the index spells the name as `Cargo.lock` does; the stored filter entry is lower case).
    pub async fn locate(
        &self,
        name: &str,
        version: &str,
        digest: &str,
    ) -> Result<(Located, Published), Failure> {
        let line = self
            .index(name)
            .await?
            .into_iter()
            .find(|line| line.vers == version && format!("sha256:{}", line.cksum) == digest)
            .ok_or_else(|| {
                Failure::new(
                    FailureCode::NotFound,
                    format!("the index no longer has {name} {version} with this checksum"),
                )
            })?;
        let (dl, config) = self.config().await?;
        let url = config
            .join(&download(&dl, &line))
            .map_err(|error| invalid("the crate URL from dl", error))?;
        let located = Located {
            url,
            format: Format::TarGz,
        };
        Ok((located, Self::published(&line.name, &line.vers)))
    }
}

#[cfg(test)]
mod tests;
