//! The XML bodies of the S3 stub's answers: the bucket and object lists and the S3 errors.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use super::super::BUCKET;

const NAMESPACE: &str = "http://s3.amazonaws.com/doc/2006-03-01/";

/// One page of `ListObjectsV2`: what the request asked for and the keys that it gets.
pub struct Page<'a> {
    pub prefix: &'a str,
    pub max_keys: usize,
    /// Keys in order, each with the size of its object.
    pub keys: Vec<(&'a str, usize)>,
    /// The key to continue after, when more keys match.
    pub next: Option<&'a str>,
    /// True when the request asked for `encoding-type=url`.
    pub url_encoded: bool,
}

pub fn list_bucket() -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult xmlns="{NAMESPACE}"><Name>{BUCKET}</Name><Prefix></Prefix><KeyCount>0</KeyCount><MaxKeys>1000</MaxKeys><IsTruncated>false</IsTruncated></ListBucketResult>"#
    )
    .into_bytes()
}

/// The `ListObjectsV2` answer for `page`.
pub fn list_objects(page: &Page<'_>) -> Vec<u8> {
    // The tests' keys hold no XML special character, so the text needs no XML escape.
    let text = |value: &str| {
        if page.url_encoded {
            utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
        } else {
            value.to_owned()
        }
    };
    let contents: String = page
        .keys
        .iter()
        .map(|(key, size)| {
            format!(
                "<Contents><Key>{}</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><ETag>&quot;stub&quot;</ETag><Size>{size}</Size><StorageClass>STANDARD</StorageClass></Contents>",
                text(key)
            )
        })
        .collect();
    let encoding = if page.url_encoded {
        "<EncodingType>url</EncodingType>"
    } else {
        ""
    };
    // S3 never encodes the token; the client sends it back as it is.
    let next = page.next.map_or_else(String::new, |key| {
        format!("<NextContinuationToken>{key}</NextContinuationToken>")
    });
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult xmlns="{NAMESPACE}"><Name>{BUCKET}</Name><Prefix>{}</Prefix><KeyCount>{}</KeyCount><MaxKeys>{}</MaxKeys>{encoding}<IsTruncated>{}</IsTruncated>{next}{contents}</ListBucketResult>"#,
        text(page.prefix),
        page.keys.len(),
        page.max_keys,
        page.next.is_some(),
    )
    .into_bytes()
}

pub fn list_buckets(bucket_exists: bool) -> Vec<u8> {
    let bucket = if bucket_exists {
        format!(
            "<Bucket><Name>{BUCKET}</Name><CreationDate>2026-01-01T00:00:00.000Z</CreationDate></Bucket>"
        )
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListAllMyBucketsResult xmlns="{NAMESPACE}"><Owner><ID>stub</ID></Owner><Buckets>{bucket}</Buckets></ListAllMyBucketsResult>"#
    )
    .into_bytes()
}

pub fn no_such_bucket() -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Error><Code>NoSuchBucket</Code><Message>The specified bucket does not exist</Message><BucketName>{BUCKET}</BucketName><RequestId>stub</RequestId></Error>"#
    )
    .into_bytes()
}

pub fn no_such_key() -> Vec<u8> {
    error("NoSuchKey", "The specified key does not exist.")
}

/// The answer to a PUT with `If-None-Match: *` for a key that exists.
pub fn precondition_failed() -> Vec<u8> {
    error(
        "PreconditionFailed",
        "At least one of the pre-conditions you specified did not hold",
    )
}

pub fn internal_error() -> Vec<u8> {
    error(
        "InternalError",
        "We encountered an internal error. Please try again.",
    )
}

fn error(code: &str, message: &str) -> Vec<u8> {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Error><Code>{code}</Code><Message>{message}</Message><RequestId>stub</RequestId></Error>"#
    )
    .into_bytes()
}
