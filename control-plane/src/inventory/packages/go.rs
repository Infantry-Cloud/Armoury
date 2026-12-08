//! Go module proxies (the `GOPROXY` protocol): `@v/list` per module path and each version's zip,
//! hashed as served once (the protocol has no checksum; `h1:` sums live in the checksum database).

use armoury_httpapi::models::FailureCode;
use reqwest::Url;

use super::{
    Feed, Located, Published,
    archive::{Format, Limits},
    measure::{BUDGET, Known, measured},
    name_page, path_segment,
};
use crate::inventory::{
    Failure,
    connector::Item,
    discovery::{Cursor, Page},
};

const NAME_LIMIT: usize = 255;

/// One module path: `/`-separated elements of letters, digits and `-._~`, none starting or ending
/// with `.`; the first is a lower-case host name with a dot.
pub fn entry(text: &str) -> bool {
    let mut elements = text.split('/');
    let host = elements.next().unwrap_or_default();
    let host_ok = host.contains('.')
        && !host.starts_with('-')
        && host.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-')
        });
    let element = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
            })
    };
    text.len() <= NAME_LIMIT && host_ok && element(host) && elements.all(element)
}

/// The proxy's case encoding: each upper-case letter becomes `!` and its lower case.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_uppercase() {
            out.push('!');
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }
    out
}

/// The versions of an `@v/list` body; a line that is no version is left out.
pub fn versions(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| {
            let usable = line.starts_with('v') && path_segment(line);
            if !usable {
                tracing::warn!(
                    version = line,
                    "a Go module version is not usable; not recorded"
                );
            }
            usable
        })
        .map(str::to_owned)
        .collect()
}

pub struct Go {
    feed: Feed,
}

impl Go {
    pub fn new(feed: Feed) -> Self {
        Self { feed }
    }

    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// `<module>/@v/<file>`, both escaped.
    fn at(&self, module: &str, file: &str) -> Url {
        self.feed
            .at(&format!("{}/@v/{}", escape(module), escape(file)))
    }

    async fn list(&self, module: &str) -> Result<Vec<String>, Failure> {
        let (body, _, _) = self
            .feed
            .read(self.at(module, "list"), "text/plain, */*")
            .await?;
        Ok(versions(&body))
    }

    /// The first module's version list answers.
    pub async fn test(&self, entries: &[String]) -> Result<(), Failure> {
        match entries.first() {
            Some(module) => self.list(module).await.map(|_| ()),
            None => Ok(()),
        }
    }

    pub fn next_page(entries: &[String], cursor: &Cursor) -> Page {
        name_page(entries, cursor)
    }

    /// The versions of `module`, new ones hashed within the budget; None when the proxy does not
    /// have it (404, or 410 as `proxy.golang.org` answers).
    pub async fn items(&self, module: &str, known: &Known) -> Result<Option<Vec<Item>>, Failure> {
        let versions = match self.list(module).await {
            Ok(versions) => versions,
            Err(failure) if failure.code == FailureCode::NotFound => return Ok(None),
            Err(failure) => return Err(failure),
        };
        let limit = Limits::PRODUCTION.download;
        let items = measured(module, versions, known, BUDGET, |version| async move {
            let zip = self.at(module, &format!("{version}.zip"));
            match self.feed.measure(zip, limit).await {
                Ok(digest) => Ok(Some(digest)),
                // Gone or too large stays so on every run: leave the version out, not the module.
                Err(failure)
                    if matches!(
                        failure.code,
                        FailureCode::NotFound | FailureCode::InvalidResponse
                    ) =>
                {
                    tracing::warn!(
                        module,
                        version,
                        reason = failure.message,
                        "a listed Go module version has no usable zip; not recorded"
                    );
                    Ok(None)
                }
                Err(failure) => Err(failure),
            }
        })
        .await?;
        Ok(Some(items))
    }

    /// The module version as Syft names a required module: `go-module`,
    /// `pkg:golang/<module path>@<version>`, the path in its own case (not the proxy's `!` form).
    pub fn published(module: &str, version: &str) -> Published {
        Published::new("golang", "go-module", module, version)
    }

    /// The zip of `version`; the download checks it against the recorded digest.
    pub fn locate(&self, module: &str, version: &str) -> Located {
        Located {
            url: self.at(module, &format!("{version}.zip")),
            format: Format::Zip,
        }
    }
}

#[cfg(test)]
mod tests;
