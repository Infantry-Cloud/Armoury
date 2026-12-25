//! Object store capability: S3 settings, the bucket check and create, and content-addressed objects.

mod content;
mod once;

pub use content::content_key;

use std::time::{Duration, Instant};

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle, actions};

/// Presigned URLs live only for the one request that uses them.
const SIGNATURE_LIFETIME: Duration = Duration::from_secs(60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(1);
/// AWS needs a location constraint everywhere except its default region.
const DEFAULT_REGION: &str = "us-east-1";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not set")]
    MissingSetting(&'static str),
    #[error("{name} has an invalid value {value:?}")]
    InvalidSetting { name: &'static str, value: String },
    #[error("the object store at {endpoint} did not answer: {source}")]
    Unreachable {
        endpoint: String,
        source: reqwest::Error,
    },
    #[error("the object store answered {status} for bucket {bucket}")]
    Status {
        bucket: String,
        status: reqwest::StatusCode,
    },
    #[error("building the object store client failed: {0}")]
    Client(#[from] reqwest::Error),
    #[error("the object {key} has content with another digest ({found})")]
    DigestMismatch { key: String, found: String },
    #[error("the object {key} exists with other content and is never replaced")]
    Taken { key: String },
    #[error("the object store answered {status} for {key}")]
    ObjectStatus {
        key: String,
        status: reqwest::StatusCode,
    },
    #[error("the object list is not readable: {0}")]
    List(String),
}

/// The configured bucket and its keys. The secret key never appears in `Debug` output.
#[derive(Clone)]
pub struct Store {
    bucket: Bucket,
    credentials: Credentials,
    endpoint: String,
    http: reqwest::Client,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Store")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket.name())
            .finish_non_exhaustive()
    }
}

/// S3 settings from `ARMOURY_S3_*`.
pub struct Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl Config {
    pub fn from_env() -> Result<Self, Error> {
        let path_style = match optional("ARMOURY_S3_PATH_STYLE").as_deref() {
            None | Some("true") => true,
            Some("false") => false,
            Some(other) => {
                return Err(Error::InvalidSetting {
                    name: "ARMOURY_S3_PATH_STYLE",
                    value: other.to_owned(),
                });
            }
        };
        Ok(Self {
            endpoint: required("ARMOURY_S3_ENDPOINT")?,
            bucket: required("ARMOURY_S3_BUCKET")?,
            region: optional("ARMOURY_S3_REGION").unwrap_or_else(|| DEFAULT_REGION.to_owned()),
            path_style,
            access_key_id: required("ARMOURY_S3_ACCESS_KEY_ID")?,
            secret_access_key: required("ARMOURY_S3_SECRET_ACCESS_KEY")?,
        })
    }
}

impl Store {
    pub fn new(config: Config) -> Result<Self, Error> {
        let invalid_endpoint = || Error::InvalidSetting {
            name: "ARMOURY_S3_ENDPOINT",
            value: config.endpoint.clone(),
        };
        let style = if config.path_style {
            UrlStyle::Path
        } else {
            UrlStyle::VirtualHost
        };
        let url = config.endpoint.parse().map_err(|_| invalid_endpoint())?;
        let bucket = Bucket::new(url, style, config.bucket.clone(), config.region.clone())
            .map_err(|_| invalid_endpoint())?;
        let credentials = Credentials::new(config.access_key_id, config.secret_access_key);
        // NOTE: no proxy from the environment; the store is the only S3 destination (NFR4).
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .no_proxy()
            .build()?;
        Ok(Self {
            bucket,
            credentials,
            endpoint: config.endpoint,
            http,
        })
    }

    pub fn bucket_name(&self) -> &str {
        self.bucket.name()
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// True when the bucket exists, false when the store answers 404.
    pub async fn bucket_exists(&self) -> Result<bool, Error> {
        let url = actions::HeadBucket::new(&self.bucket, Some(&self.credentials))
            .sign(SIGNATURE_LIFETIME);
        let response = self
            .http
            .head(url)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        match response.status() {
            status if status.is_success() => Ok(true),
            reqwest::StatusCode::NOT_FOUND => Ok(false),
            status => Err(self.status(status)),
        }
    }

    /// Creates the bucket when it does not exist; true when this call created it.
    pub async fn ensure_bucket(&self) -> Result<bool, Error> {
        if self.bucket_exists().await? {
            return Ok(false);
        }
        let url =
            actions::CreateBucket::new(&self.bucket, &self.credentials).sign(SIGNATURE_LIFETIME);
        let region = self.bucket.region();
        let body = if region == DEFAULT_REGION {
            String::new()
        } else {
            format!(
                r#"<CreateBucketConfiguration xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><LocationConstraint>{region}</LocationConstraint></CreateBucketConfiguration>"#
            )
        };
        let response = self
            .http
            .put(url)
            .body(body)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        if response.status().is_success() {
            Ok(true)
        } else {
            Err(self.status(response.status()))
        }
    }

    /// `ensure_bucket`, retried until `deadline` while the store does not answer or answers 5xx;
    /// it may start after the database. Any other non-success status fails at once.
    pub async fn ensure_bucket_until(&self, deadline: Instant) -> Result<bool, Error> {
        let mut attempt = 0_u32;
        loop {
            attempt += 1;
            match self.ensure_bucket().await {
                Err(error) if error.is_transient() && Instant::now() < deadline => {
                    tracing::warn!(attempt, %error, "object store not answering yet");
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    tokio::time::sleep(RETRY_DELAY.min(remaining)).await;
                }
                result => return result,
            }
        }
    }

    fn unreachable(&self, source: reqwest::Error) -> Error {
        // NOTE: a reqwest error carries the presigned URL; drop it so no signature is logged.
        Error::Unreachable {
            endpoint: self.endpoint.clone(),
            source: source.without_url(),
        }
    }

    fn status(&self, status: reqwest::StatusCode) -> Error {
        Error::Status {
            bucket: self.bucket.name().to_owned(),
            status,
        }
    }
}

impl Error {
    /// A store that is still starting: no answer, or a 5xx that AWS also documents as retryable.
    fn is_transient(&self) -> bool {
        match self {
            Self::Unreachable { .. } => true,
            Self::Status { status, .. } => status.is_server_error(),
            _ => false,
        }
    }
}

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn required(name: &'static str) -> Result<String, Error> {
    optional(name).ok_or(Error::MissingSetting(name))
}

#[cfg(test)]
mod tests;
