//! The sources of a bundle, each downloaded as its online update does it, validated with the
//! same parser and staged as the source's own bytes below `components/<name>/`.

mod records;

pub(super) use records::{cve_list, osv};

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use sha2::{Digest, Sha256};

use super::{
    Error,
    manifest::{Component, File, now},
};
use crate::{
    enrichment::{
        self, end_of_life, epss, kev,
        update::{self, blocking},
    },
    feeds::{self, listing::read_listing},
};

/// Where `create` fetches each source: the online updates' URLs and clients.
#[derive(Clone, Debug)]
pub struct Sources {
    pub grype: feeds::Source,
    pub enrichment: enrichment::Source,
}

/// The staging folder of one `create`.
pub(super) struct Stage<'a> {
    pub root: &'a Path,
}

impl Stage<'_> {
    /// Where component `name`'s `file` is staged, and its path in the bundle.
    pub(super) fn place(&self, name: &'static str, file: &str) -> Result<(PathBuf, String), Error> {
        let path = format!("components/{name}/{file}");
        let staged = self.root.join(&path);
        if let Some(folder) = staged.parent() {
            std::fs::create_dir_all(folder).map_err(|error| failed(name, error))?;
        }
        Ok((staged, path))
    }

    pub(super) fn write(
        &self,
        name: &'static str,
        file: &str,
        bytes: &[u8],
    ) -> Result<File, Error> {
        let (staged, path) = self.place(name, file)?;
        std::fs::write(&staged, bytes).map_err(|error| failed(name, error))?;
        Ok(File {
            path,
            size: bytes.len() as u64,
            checksum: format!("sha256:{}", hex::encode(Sha256::digest(bytes))),
        })
    }
}

pub(super) fn failed(name: &'static str, error: impl std::fmt::Display) -> Error {
    Error::Component(name, error.to_string())
}

pub(super) fn component(
    name: &str,
    source: &str,
    version: String,
    published: Timestamp,
) -> Component {
    Component {
        name: name.to_owned(),
        source: source.to_owned(),
        version,
        published: published.to_string(),
        retrieved_at: now().to_string(),
        kind: None,
        base: None,
        mode: None,
        files: Vec::new(),
    }
}

/// The archive that the Grype DB listing names, checked against the listing's SHA-256.
pub(super) async fn grype_db(
    source: &feeds::Source,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "grype_db";
    let candidate = read_listing(source)
        .await
        .map_err(|error| failed(name, error))?;
    let (staged, path) = stage.place(name, "db.tar.zst")?;
    feeds::update::download(source, &candidate, &staged)
        .await
        .map_err(|error| failed(name, error))?;
    let size = std::fs::metadata(&staged)
        .map_err(|error| failed(name, error))?
        .len();
    let published: Timestamp = candidate
        .built
        .parse()
        .map_err(|error| failed(name, format!("its build time: {error}")))?;
    let mut built = component(
        name,
        candidate.archive.as_str(),
        candidate.version,
        published,
    );
    built.files.push(File {
        path,
        size,
        checksum: candidate.checksum,
    });
    Ok(built)
}

/// The KEV catalogue, read whole by the KEV parser.
pub(super) async fn kev(
    source: &enrichment::Source,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "kev";
    let fail = |error: enrichment::Error| failed(name, error);
    let (bytes, url) = update::download(&source.http, &source.kev, kev::LIMIT)
        .await
        .map_err(fail)?;
    let (catalogue, bytes) = blocking(move || kev::parse(&bytes).map(|parsed| (parsed, bytes)))
        .await
        .map_err(fail)?;
    let mut built = component(name, url.as_str(), catalogue.version, catalogue.published);
    built
        .files
        .push(stage.write(name, "known_exploited_vulnerabilities.json", &bytes)?);
    Ok(built)
}

/// The EPSS scores of the day the current URL redirects to, gunzipped and read whole.
pub(super) async fn epss(
    source: &enrichment::Source,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "epss";
    let fail = |error: enrichment::Error| failed(name, error);
    let (bytes, url) = update::download(&source.http, &source.epss, epss::LIMIT)
        .await
        .map_err(fail)?;
    let (scores, bytes) = blocking(move || {
        let scores = epss::parse(&epss::gunzip(&bytes, epss::UNPACKED_LIMIT)?)?;
        Ok((scores, bytes))
    })
    .await
    .map_err(fail)?;
    let mut built = component(name, url.as_str(), scores.version(), scores.score_date);
    built
        .files
        .push(stage.write(name, "epss_scores.csv.gz", &bytes)?);
    Ok(built)
}

/// The endoflife.date products document, read whole by the end-of-life parser.
pub(super) async fn end_of_life(
    source: &enrichment::Source,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "end_of_life";
    let fail = |error: enrichment::Error| failed(name, error);
    let (bytes, url) = update::download(&source.http, &source.end_of_life, end_of_life::LIMIT)
        .await
        .map_err(fail)?;
    let (dataset, bytes) =
        blocking(move || end_of_life::parse(&bytes).map(|parsed| (parsed, bytes)))
            .await
            .map_err(fail)?;
    let mut built = component(name, url.as_str(), dataset.version, dataset.published);
    built
        .files
        .push(stage.write(name, "products-full.json", &bytes)?);
    Ok(built)
}
