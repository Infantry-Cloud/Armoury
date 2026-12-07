//! npm tests: the filter entries, the packument's required fields, the checksum of a version,
//! dist-tags, scope pages and scope paging against a stub search.

use std::sync::{Arc, Mutex};

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode};
use axum::{Json, Router, extract::Query, routing::get};
use serde_json::json;

use super::*;
use crate::inventory::{Credentials, Target, stub_server::serve};

/// An anonymous npm feed at `base` listing `entries`.
fn opened(base: Url, entries: &[&str]) -> (Target, Npm) {
    let target = Target {
        kind: ConnectionKind::Npm,
        url: base,
        auth_type: AuthType::Anonymous,
        mode: DiscoveryMode::RepositoryList,
        provider: None,
        repositories: entries.iter().map(|entry| (*entry).to_owned()).collect(),
    };
    let npm = Npm::new(Feed::new(
        &target,
        &Credentials::default(),
        reqwest::Client::new(),
    ));
    (target, npm)
}

fn packument(value: serde_json::Value) -> Packument {
    serde_json::from_value(value).unwrap()
}

#[test]
fn names_and_scopes_follow_npm_rules() {
    for good in [
        "left-pad",
        "@team/",
        "@team/app",
        "lodash.merge",
        "JSONStream",
        "a~b",
    ] {
        assert!(entry(good), "{good}");
    }
    for bad in [
        "",
        "@team",
        "@/app",
        "_private",
        ".hidden",
        "a/b",
        "a b",
        "@team/a/b",
        "@team//",
    ] {
        assert!(!entry(bad), "{bad}");
    }
    assert!(!entry(&"a".repeat(NAME_LIMIT + 1)));
    assert_eq!(packument_path("@team/app"), "@team%2Fapp");
}

#[test]
fn a_version_is_its_sha512_integrity_else_its_sha1_shasum() {
    let sha512 = [7_u8; 64];
    let encoded = base64::engine::general_purpose::STANDARD.encode(sha512);
    let shasum = "AB".repeat(20);
    let parsed = packument(json!({
        "name": "left-pad",
        "dist-tags": { "latest": "1.3.0", "next": "1.3.0", "old": "1.0.0" },
        "versions": {
            "1.3.0": { "dist": { "tarball": "https://r/left-pad-1.3.0.tgz",
                "integrity": format!("sha1-x sha512-{encoded}"), "shasum": shasum } },
            "1.0.0": { "dist": { "tarball": "https://r/left-pad-1.0.0.tgz", "shasum": shasum } },
            "0.1.0": { "dist": { "tarball": "https://r/left-pad-0.1.0.tgz" } },
            "": { "dist": { "tarball": "https://r/x.tgz", "shasum": shasum } },
            "1.\u{0}": { "dist": { "tarball": "https://r/x.tgz", "shasum": shasum } }
        }
    }));
    assert_eq!(
        items("left-pad", &parsed),
        [
            Item {
                digest: format!("sha1:{}", "ab".repeat(20)),
                tags: vec!["old".to_owned()],
                version: Some("1.0.0".to_owned()),
                media_type: None,
            },
            Item {
                digest: format!("sha512:{}", hex::encode(sha512)),
                tags: vec!["latest".to_owned(), "next".to_owned()],
                version: Some("1.3.0".to_owned()),
                media_type: None,
            },
        ],
        "a version without a checksum, an empty or a NUL version is not recorded"
    );
}

#[test]
fn a_packument_needs_its_name_and_versions() {
    let without_versions = serde_json::from_value::<Packument>(json!({ "name": "left-pad" }));
    assert!(without_versions.is_err());
    let without_name = serde_json::from_value::<Packument>(json!({ "versions": {} }));
    assert!(without_name.is_err());
}

#[test]
fn a_scope_page_keeps_its_own_names_and_pages_on() {
    let search: Search = serde_json::from_value(json!({
        "objects": [
            { "package": { "name": "@team/a" } },
            { "package": { "name": "@teamx/b" } },
            { "package": { "name": "other" } },
            { "package": { "name": "@team/c" } }
        ],
        "total": 10
    }))
    .unwrap();
    let (names, next) = scope_page("@team/", 0, 4, search);
    assert_eq!(names, ["@team/a", "@team/c"]);
    assert_eq!(next, Some(4));
    let last: Search = serde_json::from_value(json!({ "objects": [], "total": 10 })).unwrap();
    assert_eq!(scope_page("@team/", 4, 4, last), (Vec::new(), None));
}

#[test]
fn a_scope_page_drops_invalid_names_and_pages_on_without_a_total() {
    let objects = |names: &[&str]| -> Search {
        let objects: Vec<_> = names
            .iter()
            .map(|name| json!({ "package": { "name": name } }))
            .collect();
        serde_json::from_value(json!({ "objects": objects })).unwrap()
    };
    let (names, next) = scope_page(
        "@team/",
        0,
        3,
        objects(&["@team/a", "@team/b c", "@team/_x"]),
    );
    assert_eq!(names, ["@team/a"]);
    assert_eq!(next, Some(3), "a full page without a total pages on");
    let (_, next) = scope_page("@team/", 3, 3, objects(&["@team/d"]));
    assert_eq!(next, None, "a short page without a total is the last");
}

#[tokio::test]
async fn a_scope_reads_every_search_page_then_the_next_entry() {
    let total = SEARCH_PAGE + 3;
    let froms = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&froms);
    let search = move |Query(query): Query<BTreeMap<String, String>>| {
        let seen = Arc::clone(&seen);
        async move {
            let from: usize = query["from"].parse().unwrap();
            let size: usize = query["size"].parse().unwrap();
            seen.lock().unwrap().push(from);
            let objects: Vec<_> = (from..total.min(from + size))
                .map(|index| json!({ "package": { "name": format!("@team/p{index}") } }))
                .collect();
            Json(json!({ "objects": objects, "total": total }))
        }
    };
    let base = serve(Router::new().route("/-/v1/search", get(search))).await;
    let (target, npm) = opened(base, &["@team/", "left-pad"]);
    let first = npm
        .next_page(&target.repositories, &Cursor::default())
        .await
        .unwrap();
    assert_eq!(first.repositories.len(), SEARCH_PAGE);
    let cursor = first.next.unwrap();
    assert_eq!(cursor.entry, 0);
    let last = npm.next_page(&target.repositories, &cursor).await.unwrap();
    assert_eq!(last.repositories.len(), 3);
    assert_eq!(*froms.lock().unwrap(), [0, SEARCH_PAGE]);
    let next = last.next.unwrap();
    assert_eq!((next.entry, next.after), (1, None), "then the next entry");
}

#[tokio::test]
async fn a_packument_of_another_name_or_without_versions_is_invalid() {
    let base = serve(
        Router::new()
            .route(
                "/other",
                get(|| async { Json(json!({ "name": "else", "versions": {} })) }),
            )
            .route("/bare", get(|| async { Json(json!({ "name": "bare" })) })),
    )
    .await;
    let (_, npm) = opened(base, &["other"]);
    for name in ["other", "bare"] {
        let failure = npm.items(name).await.expect_err(name);
        assert_eq!(failure.code, FailureCode::InvalidResponse, "{name}");
    }
}
