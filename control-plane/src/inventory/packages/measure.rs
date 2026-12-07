//! Measured digests (Maven, Go): a version the connection has recorded keeps its digest, a new one
//! is measured while a package's `BUDGET` in the run lasts; the rest come in the next run.

use std::{collections::BTreeMap, future::Future, time::Duration};

use armoury_httpapi::models::FailureCode;
use aws_lc_rs::digest;
use reqwest::Url;

use super::{DOWNLOAD_TIMEOUT, Feed, WHAT, archive};
use crate::inventory::{Failure, connector::Item, providers::transport};

/// Version -> digest of a package's present artifacts.
pub type Known = BTreeMap<String, String>;

/// How long one run starts measurements of one package's new versions.
pub const BUDGET: Duration = Duration::from_secs(60);

impl Feed {
    /// The `sha256:` of `url`'s body as the feed serves it, streamed within `limit` bytes; a larger
    /// body is `invalid_response`.
    pub async fn measure(&self, url: Url, limit: u64) -> Result<String, Failure> {
        let too_large = || {
            Failure::new(
                FailureCode::InvalidResponse,
                format!("an archive is larger than {}", archive::bytes(limit)),
            )
        };
        let mut response = Self::answer(self.request(url).timeout(DOWNLOAD_TIMEOUT)).await?;
        if response
            .content_length()
            .is_some_and(|length| length > limit)
        {
            return Err(too_large());
        }
        let mut context = digest::Context::new(&digest::SHA256);
        let mut size: u64 = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| transport(WHAT, &error))?
        {
            size += chunk.len() as u64;
            if size > limit {
                return Err(too_large());
            }
            context.update(&chunk);
        }
        Ok(format!("sha256:{}", hex::encode(context.finish().as_ref())))
    }
}

/// The items of `versions`: a known digest reused, a new one measured while `budget` lasts; a
/// version that `measure` gives no digest for is left out.
// NOTE: a started measurement finishes (its request timeout bounds it): a cut one would come
// first again in every later run, and the versions after it would never be measured.
pub async fn measured<F, Fut>(
    package: &str,
    versions: Vec<String>,
    known: &Known,
    budget: Duration,
    mut measure: F,
) -> Result<Vec<Item>, Failure>
where
    F: FnMut(String) -> Fut,
    Fut: Future<Output = Result<Option<String>, Failure>>,
{
    let deadline = tokio::time::Instant::now() + budget;
    let item = |digest: String, version: String| Item {
        digest,
        tags: Vec::new(),
        version: Some(version),
        media_type: None,
    };
    let mut items = Vec::with_capacity(versions.len());
    let mut later = 0_usize;
    for version in versions {
        if let Some(digest) = known.get(&version) {
            items.push(item(digest.clone(), version));
            continue;
        }
        if later > 0 || tokio::time::Instant::now() >= deadline {
            later += 1;
            continue;
        }
        if let Some(digest) = measure(version.clone()).await? {
            items.push(item(digest, version));
        }
    }
    if later > 0 {
        tracing::info!(
            package,
            later,
            "new versions not measured within the run's budget; the next run measures them"
        );
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn known_versions_are_reused_and_measuring_starts_within_the_budget() {
        let known = Known::from([("1.0".to_owned(), "sha1:known".to_owned())]);
        let versions = ["1.0", "1.1", "1.2", "1.3"].map(str::to_owned).to_vec();
        let mut asked = Vec::new();
        let items = measured(
            "app",
            versions,
            &known,
            Duration::from_millis(300),
            |version| {
                asked.push(version.clone());
                async move {
                    match version.as_str() {
                        "1.1" => Ok(Some("sha1:new".to_owned())),
                        "1.2" => {
                            tokio::time::sleep(Duration::from_millis(900)).await;
                            Ok(Some("sha1:slow".to_owned()))
                        }
                        _ => Ok(None),
                    }
                }
            },
        )
        .await
        .unwrap();
        let found: Vec<_> = items
            .iter()
            .map(|item| (item.version.as_deref().unwrap(), item.digest.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("1.0", "sha1:known"),
                ("1.1", "sha1:new"),
                ("1.2", "sha1:slow")
            ],
            "a measurement started within the budget finishes"
        );
        assert_eq!(
            asked,
            ["1.1", "1.2"],
            "1.0 is known; 1.3 waits for the next run"
        );
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_not_measured() {
        use axum::{Router, routing::get};

        use crate::inventory::{Credentials, Target, stub_server::serve};

        let base = serve(Router::new().route("/a.zip", get(|| async { vec![b'x'; 100] }))).await;
        let target = Target {
            kind: armoury_httpapi::models::ConnectionKind::Go,
            url: base.clone(),
            auth_type: armoury_httpapi::models::AuthType::Anonymous,
            mode: armoury_httpapi::models::DiscoveryMode::RepositoryList,
            provider: None,
            repositories: vec!["example.com/app".to_owned()],
        };
        let feed = Feed::new(&target, &Credentials::default(), reqwest::Client::new());
        let url = base.join("/a.zip").unwrap();
        let sha = hex::encode(digest::digest(&digest::SHA256, &[b'x'; 100]));
        assert_eq!(
            feed.measure(url.clone(), 100).await.unwrap(),
            format!("sha256:{sha}")
        );
        let failure = feed.measure(url, 99).await.unwrap_err();
        assert_eq!(failure.code, FailureCode::InvalidResponse);
        assert_eq!(failure.message, "an archive is larger than 99 bytes");
    }

    #[tokio::test]
    async fn a_measure_failure_fails_the_package() {
        let failed = measured(
            "app",
            vec!["1".to_owned()],
            &Known::new(),
            BUDGET,
            |_| async { Err(Failure::new(FailureCode::Unreachable, "down")) },
        )
        .await;
        assert_eq!(failed.unwrap_err().code, FailureCode::Unreachable);
    }
}
