//! One check of a source: the download with its size cap and SHA-256, the unchanged and not-newer
//! cases, the validation and the activation; nothing is written on any failure.

use std::{io::Write, path::Path, time::Duration};

use jiff::{Timestamp, Unit};
use reqwest::Url;
use sha2::{Digest, Sha256};

use super::{
    Enrichment, Error, Feed, Source, end_of_life, epss, kev,
    store::{self, Entries, Snapshot},
};

pub(super) const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// What a successful check did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Activated {
        id: i64,
        version: String,
        entries: usize,
    },
    /// Nothing to write: the document is the current snapshot's, or no record changed; a detail for the log.
    Unchanged(String),
    /// The document is older than the current snapshot, or an older one already stored: nothing written.
    NotNewer(String),
}

/// A validated document.
enum Document {
    Kev(kev::Catalogue),
    Epss(epss::Scores),
    EndOfLife(end_of_life::Dataset),
}

impl Document {
    /// Gunzip and validation are CPU-bound (EPSS is about 14 MB), so they run off the async workers.
    async fn read(feed: Feed, bytes: Vec<u8>) -> Result<Self, Error> {
        tokio::task::spawn_blocking(move || match feed {
            Feed::Kev => kev::parse(&bytes).map(Self::Kev),
            Feed::Epss => epss::parse(&epss::gunzip(&bytes, epss::UNPACKED_LIMIT)?).map(Self::Epss),
            Feed::EndOfLife => end_of_life::parse(&bytes).map(Self::EndOfLife),
            Feed::CveList | Feed::Osv => Err(Error::Invalid(format!(
                "{} has records, not a document",
                feed.name()
            ))),
        })
        .await
        .map_err(|error| Error::Invalid(format!("its validation stopped: {error}")))?
    }
}

impl Enrichment {
    /// Downloads `feed`'s document and activates it when it is new and not older than the current snapshot.
    pub(super) async fn update(&self, source: &Source, feed: Feed) -> Result<Outcome, Error> {
        let (url, limit) = match feed {
            Feed::Kev => (&source.kev, kev::LIMIT),
            Feed::Epss => (&source.epss, epss::LIMIT),
            Feed::EndOfLife => (&source.end_of_life, end_of_life::LIMIT),
            Feed::CveList => return self.update_cve_list(source).await,
            Feed::Osv => return self.update_osv(source).await,
        };
        let (bytes, url) = download(&source.http, url, limit).await?;
        // The column keeps microseconds; the ledger payload must show the same time.
        let now = Timestamp::now();
        let retrieved_at = now.round(Unit::Microsecond).unwrap_or(now);
        let checksum = format!("sha256:{}", hex::encode(Sha256::digest(&bytes)));
        let current = store::current(&self.pool, feed).await?;
        if current
            .as_ref()
            .is_some_and(|current| current.checksum == checksum)
        {
            return Ok(Outcome::Unchanged(checksum));
        }
        let document = Document::read(feed, bytes).await?;
        let (version, published, model_version, entries) = match &document {
            Document::Kev(catalogue) => (
                catalogue.version.clone(),
                catalogue.published,
                None,
                Entries::Kev(&catalogue.entries),
            ),
            Document::Epss(scores) => (
                scores.version(),
                scores.score_date,
                Some(scores.model_version.as_str()),
                Entries::Epss(&scores.rows),
            ),
            Document::EndOfLife(dataset) => (
                dataset.version.clone(),
                dataset.published,
                None,
                Entries::EndOfLife(&dataset.rows),
            ),
        };
        if current.is_some_and(|current| published.as_microsecond() < current.published_us) {
            return Ok(Outcome::NotNewer(version));
        }
        let snapshot = Snapshot {
            feed,
            url: url.as_str(),
            version: &version,
            published,
            retrieved_at,
            checksum: &checksum,
            model_version,
        };
        let mut transaction = self.pool.begin().await?;
        let activated = store::activate(&mut transaction, &snapshot, &entries, None).await?;
        transaction.commit().await?;
        match activated {
            Some(id) => Ok(Outcome::Activated {
                id,
                entries: entries.len(),
                version,
            }),
            None => Ok(Outcome::NotNewer(version)),
        }
    }
}

/// Now, as the column keeps it (microseconds), so the ledger payload shows the same time.
pub(super) fn retrieved_now() -> Timestamp {
    let now = Timestamp::now();
    now.round(Unit::Microsecond).unwrap_or(now)
}

/// Runs CPU- and file-bound work off the async workers.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Invalid(format!("its validation stopped: {error}")))?
}

/// The document, at most `limit` bytes, and the URL it came from after redirects.
pub(crate) async fn download(
    http: &reqwest::Client,
    url: &Url,
    limit: u64,
) -> Result<(Vec<u8>, Url), Error> {
    let response = respond(http.get(url.clone()), url, limit, DOWNLOAD_TIMEOUT).await?;
    let final_url = response.url().clone();
    Ok((body(response, limit).await?, final_url))
}

/// The whole body of `response`, at most `limit` bytes.
pub(super) async fn body(mut response: reqwest::Response, limit: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err(too_large(limit));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Streams the document into the file `into` (at most `limit` bytes) and gives its SHA-256.
pub(crate) async fn download_file(
    http: &reqwest::Client,
    url: &Url,
    limit: u64,
    timeout: Duration,
    into: &Path,
) -> Result<String, Error> {
    let mut response = respond(http.get(url.clone()), url, limit, timeout).await?;
    let written = |error: std::io::Error| Error::Download(format!("writing it failed: {error}"));
    let mut file = std::fs::File::create(into).map_err(written)?;
    let mut hasher = Sha256::new();
    let mut size: u64 = 0;
    // ponytail: blocking writes of one chunk each on the async worker; chunks are small.
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        size += chunk.len() as u64;
        if size > limit {
            return Err(too_large(limit));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(written)?;
    }
    file.flush().map_err(written)?;
    Ok(format!("sha256:{}", hex::encode(hasher.finalize())))
}

/// The answer to `request` when it is a success and not declared larger than `limit`; 404 is `NotPublished`.
pub(super) async fn respond(
    request: reqwest::RequestBuilder,
    url: &Url,
    limit: u64,
    timeout: Duration,
) -> Result<reqwest::Response, Error> {
    checked(request.timeout(timeout).send().await, url, limit)
}

/// `sent` when it is a success and not declared larger than `limit`; 404 is `NotPublished`.
pub(super) fn checked(
    sent: Result<reqwest::Response, reqwest::Error>,
    url: &Url,
    limit: u64,
) -> Result<reqwest::Response, Error> {
    let response = sent.map_err(failed)?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(Error::NotPublished(url.path().to_owned()));
    }
    if !status.is_success() {
        return Err(Error::Download(format!("it answered HTTP {status}")));
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(too_large(limit));
    }
    Ok(response)
}

fn failed(error: reqwest::Error) -> Error {
    Error::Download(error.without_url().to_string())
}

fn too_large(limit: u64) -> Error {
    Error::Download(format!("it is larger than {limit} bytes"))
}
