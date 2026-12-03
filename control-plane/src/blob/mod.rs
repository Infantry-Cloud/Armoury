//! Object store capability: S3 settings and the bucket check and create (SBOM blobs later).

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

    /// `ensure_bucket`, retried until `deadline` while the store does not answer; it may start
    /// after the database. A non-success status fails at once.
    pub async fn ensure_bucket_until(&self, deadline: Instant) -> Result<bool, Error> {
        let mut attempt = 0_u32;
        loop {
            attempt += 1;
            match self.ensure_bucket().await {
                Err(error @ Error::Unreachable { .. }) if Instant::now() < deadline => {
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

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn required(name: &'static str) -> Result<String, Error> {
    optional(name).ok_or(Error::MissingSetting(name))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{Ipv4Addr, SocketAddr, TcpListener},
        sync::{Arc, Mutex},
    };

    use super::*;

    /// One request as the store sent it.
    #[derive(Debug)]
    struct Seen {
        line: String,
        host: String,
        body: String,
    }

    /// Answers each request on a loopback port with the next of `statuses`, recording it.
    fn listen(statuses: Vec<u16>) -> (SocketAddr, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
        let addr = listener.local_addr().expect("address");
        (addr, answer(listener, statuses))
    }

    /// A loopback address that accepts no connection: bound once, then released.
    fn closed_address() -> SocketAddr {
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .expect("bind")
            .local_addr()
            .expect("address")
    }

    fn answer(listener: TcpListener, statuses: Vec<u16>) -> Arc<Mutex<Vec<Seen>>> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            let mut statuses = statuses.into_iter();
            for mut stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let (mut host, mut length) = (String::new(), 0);
                    loop {
                        let mut header = String::new();
                        reader.read_line(&mut header).expect("header");
                        let Some((name, value)) = header.trim_end().split_once(':') else {
                            break;
                        };
                        match name.to_ascii_lowercase().as_str() {
                            "host" => value.trim().clone_into(&mut host),
                            "content-length" => length = value.trim().parse().expect("length"),
                            _ => {}
                        }
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).expect("body");
                    shared.lock().expect("lock").push(Seen {
                        line: line.trim_end().to_owned(),
                        host,
                        body: String::from_utf8(body).expect("utf-8 body"),
                    });
                    let status = statuses.next().unwrap_or(500);
                    write!(
                        stream,
                        "HTTP/1.1 {status} Stub\r\ncontent-length: 0\r\n\r\n"
                    )
                    .expect("answer");
                    line.clear();
                }
            }
        });
        seen
    }

    fn store(endpoint: String, region: &str, path_style: bool) -> Store {
        // Per-run keys: the stub checks no signature.
        let run = std::process::id().to_string();
        Store::new(Config {
            endpoint,
            bucket: "armoury".to_owned(),
            region: region.to_owned(),
            path_style,
            access_key_id: format!("key-{run}"),
            secret_access_key: format!("secret-{run}"),
        })
        .expect("store")
    }

    #[tokio::test]
    async fn creates_the_bucket_with_its_region_outside_us_east_1() {
        let (addr, seen) = listen(vec![404, 200]);
        let store = store(format!("http://{addr}"), "eu-west-1", true);
        assert!(store.ensure_bucket().await.expect("ensure bucket"));
        let seen = seen.lock().expect("lock");
        assert!(seen[1].line.starts_with("PUT /armoury"), "{seen:?}");
        assert!(
            seen[1]
                .body
                .contains("<LocationConstraint>eu-west-1</LocationConstraint>"),
            "{seen:?}"
        );
    }

    #[tokio::test]
    async fn virtual_host_style_puts_the_bucket_in_the_host_name() {
        let (addr, seen) = listen(vec![200]);
        let mut store = store(
            format!("http://localhost:{}", addr.port()),
            DEFAULT_REGION,
            false,
        );
        store.http = reqwest::Client::builder()
            .resolve("armoury.localhost", addr)
            .build()
            .expect("client");
        assert!(store.bucket_exists().await.expect("bucket check"));
        let seen = seen.lock().expect("lock");
        assert_eq!(seen[0].host, format!("armoury.localhost:{}", addr.port()));
        assert!(!seen[0].line.contains("/armoury"), "{seen:?}");
    }

    #[tokio::test]
    async fn retries_the_bucket_step_until_the_store_answers() {
        let addr = closed_address();
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            answer(TcpListener::bind(addr).expect("bind late"), vec![200])
        });
        let store = store(format!("http://{addr}"), DEFAULT_REGION, true);
        let started = Instant::now();
        let created = store
            .ensure_bucket_until(started + Duration::from_secs(20))
            .await
            .expect("the store answers before the deadline");
        assert!(!created, "the bucket exists");
        assert!(started.elapsed() >= Duration::from_secs(1), "it waited");
        assert_eq!(
            late.join().expect("late store").lock().expect("lock").len(),
            1
        );
    }

    #[tokio::test]
    async fn gives_up_on_a_silent_store_at_the_deadline() {
        let store = store(format!("http://{}", closed_address()), DEFAULT_REGION, true);
        let started = Instant::now();
        let error = store
            .ensure_bucket_until(started + Duration::from_secs(2))
            .await
            .expect_err("nothing answers");
        assert!(matches!(error, Error::Unreachable { .. }), "{error}");
        assert!(
            started.elapsed() >= Duration::from_secs(2),
            "it retried until the deadline"
        );
    }

    #[tokio::test]
    async fn maps_404_to_missing_and_403_to_an_error() {
        let (addr, _seen) = listen(vec![404, 403]);
        let store = store(format!("http://{addr}"), DEFAULT_REGION, true);
        assert!(!store.bucket_exists().await.expect("404 is an answer"));
        let error = store.bucket_exists().await.expect_err("403 is an error");
        assert!(
            matches!(error, Error::Status { status, .. } if status == reqwest::StatusCode::FORBIDDEN),
            "{error}"
        );
    }
}
