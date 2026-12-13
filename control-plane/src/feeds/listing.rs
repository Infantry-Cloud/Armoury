//! The Grype DB listing: where the update reads it, and its checks before any download.

use std::time::Duration;

use reqwest::Url;
use serde::Deserialize;

use super::{Error, built};

/// The Grype DB listing of the pinned Grype 0.122.1's schema.
pub const LISTING: &str = "https://grype.anchore.io/databases/v6/latest.json";
/// The schema that the pinned Grype reads; another major is refused before any download.
const SCHEMA_MAJOR: &str = "v6.";
const LISTING_TIMEOUT: Duration = Duration::from_secs(60);

/// Where the update reads the listing; the archive is beside it.
#[derive(Clone, Debug)]
pub struct Source {
    pub http: reqwest::Client,
    pub listing: Url,
}

impl Source {
    /// The Grype DB listing (`ARMOURY_TEST_GRYPE_DB_LISTING` exists for tests only) and its client.
    pub fn from_env() -> Result<Self, String> {
        let name = "ARMOURY_TEST_GRYPE_DB_LISTING";
        let set = std::env::var(name).ok().filter(|value| !value.is_empty());
        if let Some(value) = &set {
            tracing::warn!(
                variable = name,
                url = value,
                "a test-only Grype DB listing is set"
            );
        }
        let value = set.unwrap_or_else(|| LISTING.to_owned());
        let listing = Url::parse(&value).map_err(|error| format!("{name} {value:?}: {error}"))?;
        // Each request sets its own timeout: the archive download takes far longer than the listing.
        // NOTE: direct, as `grype db update` connected before (README "Vulnerability scanning").
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .no_proxy()
            .build()
            .map_err(|error| format!("Grype DB HTTP client: {error}"))?;
        Ok(Self { http, listing })
    }
}

/// The listing as the Grype DB service publishes it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Listing {
    status: String,
    schema_version: String,
    built: String,
    path: String,
    checksum: String,
}

/// A listed DB that passed the listing checks.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub version: String,
    pub schema_version: String,
    pub built: String,
    pub archive: Url,
    pub checksum: String,
}

/// The listing, read and checked.
pub(super) async fn read_listing(source: &Source) -> Result<Candidate, Error> {
    let failed = |error: reqwest::Error| Error::Listing(error.without_url().to_string());
    let response = source
        .http
        .get(source.listing.clone())
        .timeout(LISTING_TIMEOUT)
        .send()
        .await
        .map_err(failed)?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Listing(format!("it answered HTTP {status}")));
    }
    let body = response.bytes().await.map_err(failed)?;
    let listing: Listing = serde_json::from_slice(&body)
        .map_err(|error| Error::Listing(format!("it is not a listing: {error}")))?;
    candidate(listing, &source.listing)
}

/// The checks of a listing before any download; the archive is the file `path` beside the listing.
pub(super) fn candidate(listing: Listing, url: &Url) -> Result<Candidate, Error> {
    let refuse = |reason: String| Err(Error::Listing(reason));
    if listing.status != "active" {
        return refuse(format!("its status is {:?}, not active", listing.status));
    }
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let schema_ok = listing
        .schema_version
        .strip_prefix(SCHEMA_MAJOR)
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(minor, patch)| numeric(minor) && numeric(patch));
    if !schema_ok {
        return refuse(format!(
            "its schema version {:?} is not v6.<n>.<n>",
            listing.schema_version
        ));
    }
    // The version names a folder, so the build time is exactly a UTC time like the DB column's.
    let version = format!("{}_{}", listing.schema_version, listing.built);
    let time_bytes = |byte: u8| byte.is_ascii_digit() || b"-:.TZ".contains(&byte);
    let time_ok = listing.built.bytes().all(time_bytes) && listing.built.contains('T');
    if !time_ok || built(&version).is_none() {
        return refuse(format!(
            "its build time {:?} is not a UTC time",
            listing.built
        ));
    }
    let hex = listing.checksum.strip_prefix("sha256:").unwrap_or_default();
    let lower_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    if hex.len() != 64 || !hex.bytes().all(lower_hex) {
        return refuse(format!(
            "its checksum {:?} is not sha256:<64 hex>",
            listing.checksum
        ));
    }
    let one_segment = !listing.path.is_empty()
        && listing.path != "."
        && listing.path != ".."
        && !listing.path.contains(['/', '\\', '?', '#', '%']);
    if !one_segment {
        return refuse(format!("its path {:?} is not one file name", listing.path));
    }
    let mut archive = url.clone();
    archive.set_query(None);
    archive.set_fragment(None);
    archive
        .path_segments_mut()
        .map_err(|()| Error::Listing(format!("{url} has no path")))?
        .pop()
        .push(&listing.path);
    Ok(Candidate {
        version,
        schema_version: listing.schema_version,
        built: listing.built,
        archive,
        checksum: listing.checksum,
    })
}
