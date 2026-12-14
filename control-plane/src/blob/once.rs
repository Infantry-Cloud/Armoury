//! Write-once objects by name (the signed ledger checkpoints): a PUT that never replaces an object,
//! a read and the keys under a prefix.

use rusty_s3::{S3Action, actions};

use super::{Error, SIGNATURE_LIFETIME, Store};

impl Store {
    /// Writes `bytes` under `key` with `If-None-Match: *`; an object that exists is read and must
    /// hold the same bytes (then it counts as written), else `Error::Taken`. Never replaces it.
    pub async fn put_once(&self, key: &str, bytes: &[u8]) -> Result<(), Error> {
        let mut action = actions::PutObject::new(&self.bucket, Some(&self.credentials), key);
        action.headers_mut().insert("if-none-match", "*");
        let url = action.sign(SIGNATURE_LIFETIME);
        let response = self
            .http
            .put(url)
            .header("if-none-match", "*")
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        match response.status() {
            status if status.is_success() => Ok(()),
            reqwest::StatusCode::PRECONDITION_FAILED => match self.get_object(key).await? {
                Some(existing) if existing == bytes => Ok(()),
                _ => Err(Error::Taken {
                    key: key.to_owned(),
                }),
            },
            status => Err(object_status(key, status)),
        }
    }

    /// The bytes of the object `key`, or None when the store answers 404 for it.
    pub async fn get_object(&self, key: &str) -> Result<Option<Vec<u8>>, Error> {
        let url = actions::GetObject::new(&self.bucket, Some(&self.credentials), key)
            .sign(SIGNATURE_LIFETIME);
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        match response.status() {
            status if status.is_success() => {
                let bytes = response.bytes().await;
                Ok(Some(
                    bytes.map_err(|source| self.unreachable(source))?.to_vec(),
                ))
            }
            reqwest::StatusCode::NOT_FOUND if !no_such_bucket(response).await => Ok(None),
            status => Err(object_status(key, status)),
        }
    }

    /// Every key under `prefix`, in key order; a missing bucket is an error, not an empty list.
    pub async fn list_keys(&self, prefix: &str) -> Result<Vec<String>, Error> {
        let mut keys = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut action = actions::ListObjectsV2::new(&self.bucket, Some(&self.credentials));
            action.with_prefix(prefix);
            if let Some(token) = &token {
                action.with_continuation_token(token.clone());
            }
            let url = action.sign(SIGNATURE_LIFETIME);
            let response = self
                .http
                .get(url)
                .send()
                .await
                .map_err(|source| self.unreachable(source))?;
            if !response.status().is_success() {
                return Err(object_status(prefix, response.status()));
            }
            let text = response
                .text()
                .await
                .map_err(|source| self.unreachable(source))?;
            let page = actions::ListObjectsV2::parse_response(&text)
                .map_err(|error| Error::List(error.to_string()))?;
            keys.extend(page.contents.into_iter().map(|object| object.key));
            match page.next_continuation_token {
                Some(next) => token = Some(next),
                None => break,
            }
        }
        keys.sort();
        Ok(keys)
    }
}

/// True when a 404 answer names the bucket, not the object (S3 error code `NoSuchBucket`).
async fn no_such_bucket(response: reqwest::Response) -> bool {
    response
        .text()
        .await
        .is_ok_and(|body| body.contains("<Code>NoSuchBucket</Code>"))
}

fn object_status(key: &str, status: reqwest::StatusCode) -> Error {
    Error::ObjectStatus {
        key: key.to_owned(),
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{listen, listen_with, store};

    const FIRST_PAGE: &str = r#"<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><IsTruncated>true</IsTruncated><NextContinuationToken>page-2</NextContinuationToken><Contents><Key>ledger/checkpoints/b.json</Key></Contents></ListBucketResult>"#;
    const LAST_PAGE: &str = r#"<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><IsTruncated>false</IsTruncated><Contents><Key>ledger/checkpoints/a.json</Key></Contents></ListBucketResult>"#;

    #[tokio::test]
    async fn a_write_once_put_never_replaces_and_accepts_the_same_bytes() {
        // PUT 200; PUT 412 then GET 200 with the stub's empty body; the last GET answers 404.
        let (addr, seen) = listen(vec![200, 412, 200, 404]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        store
            .put_once("ledger/a.json", b"")
            .await
            .expect("first put");
        // An empty body equals the stub's empty answer, so the second put counts as written.
        store
            .put_once("ledger/a.json", b"")
            .await
            .expect("same bytes");
        let missing = store
            .get_object("ledger/b.json")
            .await
            .expect("404 is an answer");
        assert_eq!(missing, None);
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
        assert_eq!(methods, ["PUT", "PUT", "GET", "GET"], "{lines:?}");
    }

    #[tokio::test]
    async fn a_write_once_put_with_other_bytes_is_taken_and_a_5xx_is_an_error() {
        let (addr, _seen) = listen(vec![412, 200, 500]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        let taken = store
            .put_once("ledger/a.json", b"ours")
            .await
            .expect_err("taken");
        assert!(matches!(taken, super::Error::Taken { .. }), "{taken}");
        let failed = store
            .put_once("ledger/a.json", b"ours")
            .await
            .expect_err("500");
        assert!(
            matches!(failed, super::Error::ObjectStatus { .. }),
            "{failed}"
        );
    }

    #[tokio::test]
    async fn a_list_that_the_store_refuses_is_an_error() {
        let (addr, seen) = listen(vec![404]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        assert!(store.list_keys("ledger/checkpoints/").await.is_err());
        let line = seen.lock().expect("lock")[0].line.clone();
        assert!(
            line.contains("list-type=2") && line.contains("prefix=ledger%2Fcheckpoints%2F"),
            "{line}"
        );
    }

    #[tokio::test]
    async fn a_list_follows_the_continuation_token_to_the_last_page() {
        let (addr, seen) = listen_with(vec![(200, FIRST_PAGE), (200, LAST_PAGE)]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        let keys = store
            .list_keys("ledger/checkpoints/")
            .await
            .expect("two pages");
        assert_eq!(
            keys,
            ["ledger/checkpoints/a.json", "ledger/checkpoints/b.json"]
        );
        let seen = seen.lock().expect("lock");
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(!seen[0].line.contains("continuation-token"), "{seen:?}");
        assert!(
            seen[1].line.contains("continuation-token=page-2"),
            "{seen:?}"
        );
    }

    #[tokio::test]
    async fn a_taken_key_that_holds_the_same_bytes_counts_as_written() {
        let (addr, seen) = listen_with(vec![(412, ""), (200, "signed")]);
        let store = store(format!("http://{addr}"), "us-east-1", true);
        store
            .put_once("ledger/a.json", b"signed")
            .await
            .expect("same bytes");
        let methods: Vec<String> = seen
            .lock()
            .expect("lock")
            .iter()
            .map(|seen| seen.line.split(' ').next().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(methods, ["PUT", "GET"]);
    }
}
