//! One check of a source: the download with its size cap and SHA-256, the unchanged and not-newer
//! cases, the validation and the activation; nothing is written on any failure.

use std::time::Duration;

use jiff::{Timestamp, Unit};
use reqwest::Url;
use sha2::{Digest, Sha256};

use super::{
    Enrichment, Error, Feed, Source, epss, kev,
    store::{self, Entries, Snapshot},
};

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// What a successful check did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Activated {
        id: i64,
        version: String,
        entries: usize,
    },
    /// The document is the current snapshot's: nothing written.
    Unchanged(String),
    /// The document is older than the current snapshot, or an older one already stored: nothing written.
    NotNewer(String),
}

/// A validated document.
enum Document {
    Kev(kev::Catalogue),
    Epss(epss::Scores),
}

impl Document {
    /// Gunzip and validation are CPU-bound (EPSS is about 14 MB), so they run off the async workers.
    async fn read(feed: Feed, bytes: Vec<u8>) -> Result<Self, Error> {
        tokio::task::spawn_blocking(move || match feed {
            Feed::Kev => kev::parse(&bytes).map(Self::Kev),
            Feed::Epss => epss::parse(&epss::gunzip(&bytes, epss::UNPACKED_LIMIT)?).map(Self::Epss),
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
        match store::activate(&self.pool, &snapshot, &entries).await? {
            Some(id) => Ok(Outcome::Activated {
                id,
                entries: entries.len(),
                version,
            }),
            None => Ok(Outcome::NotNewer(version)),
        }
    }
}

/// The document, at most `limit` bytes, and the URL it came from after redirects.
async fn download(http: &reqwest::Client, url: &Url, limit: u64) -> Result<(Vec<u8>, Url), Error> {
    let failed = |error: reqwest::Error| Error::Download(error.without_url().to_string());
    let mut response = http
        .get(url.clone())
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .map_err(failed)?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Download(format!("it answered HTTP {status}")));
    }
    let too_large = || Error::Download(format!("it is larger than {limit} bytes"));
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(too_large());
    }
    let final_url = response.url().clone();
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok((bytes, final_url))
}
