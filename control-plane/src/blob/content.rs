//! Content-addressed objects: large evidence content (SBOMs, scan output) under `sha256/<hex>`.

use rusty_s3::{S3Action, actions};
use sha2::{Digest, Sha256};

use std::time::Duration;

use super::{Error, SIGNATURE_LIFETIME, Store};

/// Large content (an SBOM, scan output) needs longer than the client's short default request timeout.
const CONTENT_TIMEOUT: Duration = Duration::from_secs(120);

/// The key of `bytes`: the hex SHA-256 of the content under `sha256/`.
pub fn content_key(bytes: &[u8]) -> String {
    format!("sha256/{}", hex::encode(Sha256::digest(bytes)))
}

impl Store {
    /// Stores `bytes` under its digest and gives the key; an object that exists is never
    /// overwritten (ARCH32), because the same key can only hold the same content.
    pub async fn put_content(&self, bytes: Vec<u8>) -> Result<String, Error> {
        let key = content_key(&bytes);
        if self.object_exists(&key).await? {
            return Ok(key);
        }
        let url = actions::PutObject::new(&self.bucket, Some(&self.credentials), &key)
            .sign(SIGNATURE_LIFETIME);
        let response = self
            .http
            .put(url)
            .timeout(CONTENT_TIMEOUT)
            .body(bytes)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        if response.status().is_success() {
            Ok(key)
        } else {
            Err(self.status(response.status()))
        }
    }

    /// Reads the object `key` (`sha256/<hex>`) and checks that its content has that digest.
    pub async fn get_content(&self, key: &str) -> Result<Vec<u8>, Error> {
        let url = actions::GetObject::new(&self.bucket, Some(&self.credentials), key)
            .sign(SIGNATURE_LIFETIME);
        let response = self
            .http
            .get(url)
            .timeout(CONTENT_TIMEOUT)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        if !response.status().is_success() {
            return Err(self.status(response.status()));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|source| self.unreachable(source))?
            .to_vec();
        let found = content_key(&bytes);
        if found == key {
            Ok(bytes)
        } else {
            Err(Error::DigestMismatch {
                key: key.to_owned(),
                found,
            })
        }
    }

    /// True when the object exists, false when the store answers 404.
    async fn object_exists(&self, key: &str) -> Result<bool, Error> {
        let url = actions::HeadObject::new(&self.bucket, Some(&self.credentials), key)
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::{listen, store};
    use super::*;

    #[tokio::test]
    async fn content_is_addressed_by_digest_and_never_overwritten() {
        let content = b"sbom".to_vec();
        let key = content_key(&content);
        assert_eq!(
            key,
            "sha256/98f3ae1ef67113d8140d4f6cb8d2830070e21ea48f091be519659846c771a374"
        );
        // HEAD 404 then PUT; then HEAD 200 and no PUT.
        let (addr, seen) = listen(vec![404, 200, 200]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        assert_eq!(
            store.put_content(content.clone()).await.expect("first put"),
            key
        );
        assert_eq!(store.put_content(content).await.expect("second put"), key);
        let lines: Vec<String> = seen
            .lock()
            .expect("lock")
            .iter()
            .map(|seen| seen.line.clone())
            .collect();
        let methods: Vec<&str> = lines
            .iter()
            .filter_map(|line| line.split(' ').next())
            .collect();
        assert_eq!(methods, ["HEAD", "PUT", "HEAD"], "{lines:?}");
        assert!(lines[1].contains(&format!("/armoury/{key}")), "{lines:?}");
    }
}
