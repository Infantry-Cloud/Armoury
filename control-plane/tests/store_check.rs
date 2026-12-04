//! Story 2.1 object store tests (AC 1, AC 9; no database): `armoury store-check` writes one object
//! under the SHA-256 of its content, never overwrites an object, and checks what it reads back.

mod blackbox;

use std::time::Duration;

use blackbox::{Settings, TestResult, s3_stub::S3Stub};
use sha2::{Digest, Sha256};

const RUN_LIMIT: Duration = Duration::from_secs(60);

#[test]
fn store_check_writes_an_object_under_its_digest_and_reads_it_back() -> TestResult {
    let store = S3Stub::start(true)?;
    let settings = Settings::without_database(&store.endpoint())?;

    // Two runs: whether or not they write the same content, no key is written twice.
    for run in 1..=2 {
        let finished = settings.store_check(RUN_LIMIT)?;
        assert_eq!(
            finished.code,
            Some(0),
            "store-check, run {run}:\n{}",
            finished.output
        );
        assert!(
            !finished.output.contains(&settings.s3_secret_access_key),
            "the secret access key is in the output:\n{}",
            finished.output
        );
    }

    let objects = store.objects();
    assert!(
        (1..=2).contains(&objects.len()),
        "one object for each content: {:?}",
        store.requests()
    );
    for (key, bytes) in &objects {
        assert!(!bytes.is_empty(), "{key} has content");
        assert_eq!(
            key,
            &format!("sha256/{}", hex::encode(Sha256::digest(bytes))),
            "the key is the SHA-256 of the content"
        );
        let calls: Vec<String> = store
            .object_calls()
            .into_iter()
            .filter(|(_, called)| called == key)
            .map(|(method, _)| method)
            .collect();
        let position = |method: &str| calls.iter().position(|called| called == method);
        let last_get = calls.iter().rposition(|called| called == "GET");
        assert_eq!(
            calls.iter().filter(|called| *called == "PUT").count(),
            1,
            "{key} is written once: {calls:?}"
        );
        let order = (position("HEAD"), position("PUT"), last_get);
        assert!(
            matches!(order, (Some(head), Some(put), Some(get)) if head < put && put < get),
            "{key}: HEAD before PUT, then the object is read back: {calls:?}"
        );
    }
    Ok(())
}

#[test]
fn an_existing_object_is_not_overwritten_and_other_content_is_refused() -> TestResult {
    let store = S3Stub::start(true)?;
    // Every key exists already, with content that does not have the digest of the key.
    store.answer_every_object_with(b"content with another digest");
    let settings = Settings::without_database(&store.endpoint())?;

    let finished = settings.store_check(RUN_LIMIT)?;
    let calls = store.object_calls();
    assert!(
        calls.iter().any(|(method, _)| method == "GET"),
        "store-check reads the object back: {calls:?}\n{}",
        finished.output
    );
    assert!(
        !calls.iter().any(|(method, _)| method == "PUT"),
        "an object that exists is never overwritten: {calls:?}"
    );
    assert!(
        finished.code.is_some_and(|code| code != 0),
        "content with another digest is an error: exit {:?}:\n{}",
        finished.code,
        finished.output
    );
    assert!(
        finished.output.to_lowercase().contains("digest"),
        "the error names the digest:\n{}",
        finished.output
    );
    Ok(())
}
