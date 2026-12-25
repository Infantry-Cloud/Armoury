//! Package feeds (npm, PyPI, Maven, Cargo, Go): feed HTTP with Basic only to the connection's
//! origin, the filter entries, and the archive a package SBOM is made from (fetched and checked).

pub mod archive;
mod cargo;
mod go;
mod html;
mod maven;
mod measure;
mod npm;
mod published;
mod pypi;

use std::{
    io::Write,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode, FailureCode};
use reqwest::{RequestBuilder, Response, Url, header};

pub use cargo::Cargo;
pub use go::Go;
pub use maven::Maven;
pub use measure::Known;
pub use npm::Npm;
pub use published::{Published, encoded_path, purl};
pub use pypi::{Pypi, normalise as pypi_name};

use super::{
    Credentials, Error, Failure, Target, basic_header_value,
    connections::same_origin,
    discovery::{Cursor, Page},
    providers::{status_failure, transport},
};
use archive::{Checksum, Format, Limits};

/// The download sets its own limit: the shared client's 30 s is for listings.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const WHAT: &str = "the feed";
/// The most of a non-success answer's body read for its message.
const ERROR_BODY: usize = 4 << 10;

/// Where a version's archive is and how it is packed.
pub struct Located {
    pub url: Url,
    pub format: Format,
}

/// The feed rules of a connection input: repository list, anonymous or Basic, entries of the kind;
/// gives the entries as stored (PyPI names normalised), each once.
pub fn check(
    kind: ConnectionKind,
    mode: DiscoveryMode,
    auth_type: AuthType,
    entries: &[String],
) -> Result<Vec<String>, String> {
    if mode != DiscoveryMode::RepositoryList {
        return Err("a package feed takes the repository-list mode".to_owned());
    }
    if !matches!(auth_type, AuthType::Anonymous | AuthType::Basic) {
        return Err("a package feed takes no credentials or a user name and password".to_owned());
    }
    type Rules = (fn(&str) -> bool, fn(&str) -> String);
    let (valid, stored): Rules = match kind {
        ConnectionKind::Npm => (npm::entry, str::to_owned),
        ConnectionKind::Pypi => (pypi::entry, pypi::normalise),
        ConnectionKind::Maven => (maven::entry, str::to_owned),
        ConnectionKind::Cargo => (cargo::entry, str::to_ascii_lowercase),
        ConnectionKind::Go => (go::entry, str::to_owned),
        ConnectionKind::Registry => return Err("a registry is not a package feed".to_owned()),
    };
    if let Some(bad) = entries.iter().find(|entry| !valid(entry)) {
        return Err(format!("{bad:?} is not a {kind} package name or filter"));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut kept = Vec::with_capacity(entries.len());
    for entry in entries {
        let entry = stored(entry);
        if !seen.insert(entry.clone()) {
            return Err(format!("{entry:?} is listed more than once"));
        }
        kept.push(entry);
    }
    Ok(kept)
}

/// One feed: its URL, the shared client and the Basic credentials, sent only to its own origin.
pub struct Feed {
    base: Url,
    http: reqwest::Client,
    basic: Option<(String, String)>,
}

impl Feed {
    pub fn new(target: &Target, credentials: &Credentials, http: reqwest::Client) -> Self {
        let basic = match (&credentials.username, &credentials.password) {
            (Some(user), Some(password)) if target.auth_type == AuthType::Basic => {
                Some((user.clone(), password.clone()))
            }
            _ => None,
        };
        Self {
            base: target.url.clone(),
            http,
            basic,
        }
    }

    pub fn secrets(&self) -> Vec<String> {
        self.basic
            .iter()
            .flat_map(|(user, password)| [password.clone(), basic_header_value(user, password)])
            .collect()
    }

    /// `<feed URL path>/<path>`: a feed URL may have a path (a mirror's repository).
    fn at(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        url.set_path(&format!(
            "{}/{path}",
            self.base.path().trim_end_matches('/')
        ));
        url
    }

    fn request(&self, url: Url) -> RequestBuilder {
        let send_credentials = same_origin(&self.base, &url);
        let request = self.http.get(url);
        match &self.basic {
            Some((user, password)) if send_credentials => request.basic_auth(user, Some(password)),
            _ => request,
        }
    }

    /// A successful answer to `request`; any other status is its failure.
    async fn answer(request: RequestBuilder) -> Result<Response, Failure> {
        let mut response = request
            .send()
            .await
            .map_err(|error| transport(WHAT, &error))?;
        let status = response.status();
        if !status.is_success() {
            return Err(status_failure(
                WHAT,
                status,
                &error_body(&mut response).await,
            ));
        }
        Ok(response)
    }

    /// The body of a listing, its content type and its final URL (relative links resolve there).
    async fn read(&self, url: Url, accept: &str) -> Result<(String, String, Url), Failure> {
        let response = Self::answer(self.request(url).header(header::ACCEPT, accept)).await?;
        let final_url = response.url().clone();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let body = response
            .text()
            .await
            .map_err(|error| transport(WHAT, &error))?;
        Ok((body, content_type, final_url))
    }

    /// Downloads `url` into `into` (at most `limit` bytes), hashing while it streams; a checksum
    /// that is not `digest` refuses the archive.
    pub async fn download(
        &self,
        url: Url,
        digest: &str,
        into: &Path,
        limit: u64,
    ) -> Result<(), Error> {
        let mut checksum = Checksum::new(digest)
            .ok_or_else(|| refused(format!("the digest {digest} is in no known form")))?;
        let mut response = Self::answer(self.request(url).timeout(DOWNLOAD_TIMEOUT))
            .await
            .map_err(Error::Registry)?;
        let too_large = || refused(format!("it is larger than {}", archive::bytes(limit)));
        if response
            .content_length()
            .is_some_and(|length| length > limit)
        {
            return Err(too_large());
        }
        let written = |error: std::io::Error| refused(format!("writing it failed: {error}"));
        let mut file = std::fs::File::create(into).map_err(written)?;
        let mut size: u64 = 0;
        // ponytail: blocking writes of one chunk each on the async worker; chunks are small.
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| Error::Registry(transport(WHAT, &error)))?
        {
            size += chunk.len() as u64;
            if size > limit {
                return Err(too_large());
            }
            checksum.update(&chunk);
            file.write_all(&chunk).map_err(written)?;
        }
        file.flush().map_err(written)?;
        if !checksum.matches() {
            return Err(refused(format!(
                "its checksum does not match the feed's {digest}"
            )));
        }
        Ok(())
    }
}

/// Sets the stop flag when the attempt that unpacks is dropped: the blocking unpack outlives it.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Fetches the located archive into `run` and checks it; gives Syft's reference and the SBOM
/// caveats. A JAR stays whole (`file:`), a POM is `<run>/source/pom.xml`, an archive is unpacked
/// into `<run>/source`.
pub async fn fetch(
    feed: &Feed,
    located: Located,
    digest: &str,
    run: &Path,
) -> Result<(String, Vec<String>), Error> {
    let limits = Limits::PRODUCTION;
    let archive = run.join("archive");
    let source = run.join("source");
    let folder = |source: &Path| format!("dir:{}", source.display());
    match located.format {
        Format::Jar => {
            let jar = run.join(jar_name(&located.url));
            feed.download(located.url, digest, &jar, limits.download)
                .await?;
            return Ok((
                format!("file:{}", jar.display()),
                vec![archive::NO_LOCK_FILE.to_owned()],
            ));
        }
        Format::Pom => {
            std::fs::create_dir(&source)
                .map_err(|error| refused(format!("the folder was not created: {error}")))?;
            feed.download(
                located.url,
                digest,
                &source.join("pom.xml"),
                limits.download,
            )
            .await?;
            let caveats = archive::caveats(&source);
            return Ok((folder(&source), caveats));
        }
        Format::TarGz | Format::Zip => {}
    }
    feed.download(located.url, digest, &archive, limits.download)
        .await?;
    let stop = Arc::new(AtomicBool::new(false));
    let _stop_on_drop = StopOnDrop(Arc::clone(&stop));
    let (from, into) = (archive.clone(), source.clone());
    tokio::task::spawn_blocking(move || {
        archive::unpack(&from, located.format, &into, &limits, &stop)
    })
    .await
    .map_err(|error| refused(format!("unpacking stopped: {error}")))?
    .map_err(refused)?;
    // The archive is not part of the package; Syft reads only the source folder.
    let _ = std::fs::remove_file(&archive);
    let caveats = archive::caveats(&source);
    Ok((folder(&source), caveats))
}

/// The JAR's own file name from its URL (Syft reads it when the JAR has no `pom.properties`).
fn jar_name(url: &Url) -> String {
    url.path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|name| name.ends_with(".jar") && path_segment(name))
        .unwrap_or("package.jar")
        .to_owned()
}

/// A version or name that is one URL path segment: printable ASCII, no `/`, `\`, `?`, `#` or
/// `%`, and not `.` or `..`.
fn path_segment(text: &str) -> bool {
    !matches!(text, "" | "." | "..")
        && text.len() <= 255
        && text.bytes().all(|byte| {
            byte.is_ascii_graphic() && !matches!(byte, b'/' | b'\\' | b'?' | b'#' | b'%')
        })
}

/// An archive refusal, cut as a stored failure message is (an entry path can be of any length).
fn refused(reason: impl Into<String>) -> Error {
    Error::Archive(
        Failure::new(FailureCode::InvalidResponse, reason)
            .redacted(&[])
            .message,
    )
}

/// At most `ERROR_BODY` bytes of a non-success answer's body: a host can send any amount.
async fn error_body(response: &mut Response) -> String {
    let mut body = Vec::new();
    while body.len() < ERROR_BODY {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    body.truncate(ERROR_BODY);
    String::from_utf8_lossy(&body).into_owned()
}

/// A page of one listed package name, then the next entry.
fn name_page(entries: &[String], cursor: &Cursor) -> Page {
    let Some(entry) = entries.get(cursor.entry) else {
        return Page::default();
    };
    Page {
        repositories: vec![entry.clone()],
        next: following(entries, cursor.entry),
        listed: true,
    }
}

fn following(entries: &[String], entry: usize) -> Option<Cursor> {
    (entry + 1 < entries.len()).then(|| Cursor {
        entry: entry + 1,
        ..Cursor::default()
    })
}

/// An answer that is not as the feed's protocol says.
fn invalid(what: &str, error: impl std::fmt::Display) -> Failure {
    Failure::new(
        FailureCode::InvalidResponse,
        format!("{what} is not as expected: {error}"),
    )
}
