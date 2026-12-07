//! Maven tests: entries, metadata versions, `.sha1` bodies, the group listing, and the JAR-else-POM
//! digest with known versions reused, against a stub repository.

use std::sync::{Arc, Mutex};

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode};
use axum::{Router, extract::Request, http::StatusCode, response::IntoResponse};

use super::*;
use crate::inventory::{Credentials, Target, stub_server::serve};

const JAR_SHA1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const POM_SHA1: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn opened(base: Url) -> Maven {
    let target = Target {
        kind: ConnectionKind::Maven,
        url: base,
        auth_type: AuthType::Anonymous,
        mode: DiscoveryMode::RepositoryList,
        provider: None,
        repositories: vec!["org.example".to_owned()],
    };
    Maven::new(Feed::new(
        &target,
        &Credentials::default(),
        reqwest::Client::new(),
    ))
}

#[test]
fn entries_are_an_artifact_or_a_group() {
    for good in [
        "org.example:app",
        "org.apache.logging.log4j:log4j-core",
        "org.example",
        "com.example_x:a.b",
    ] {
        assert!(entry(good), "{good}");
    }
    for bad in [
        "",
        "org..example",
        ".org",
        "org.example:",
        ":app",
        "org.example:.app",
        "org/example",
        "org.example:app:1.0",
        "org.example:a/b",
    ] {
        assert!(!entry(bad), "{bad}");
    }
}

#[test]
fn metadata_versions_skip_snapshots() {
    let xml = r#"<?xml version="1.0"?><metadata><groupId>org.example</groupId>
        <artifactId>app</artifactId><versioning><latest>2.0-SNAPSHOT</latest>
        <versions><version>1.0</version><version> 1.1 </version><version>2.0-SNAPSHOT</version>
        <version>../x</version></versions></versioning></metadata>"#;
    assert_eq!(versions(xml).unwrap(), ["1.0", "1.1"]);
    assert_eq!(
        versions("<metadata></metadata>").unwrap(),
        Vec::<String>::new()
    );
    assert!(versions("<html>Sign in</html>").is_err());
}

#[test]
fn sha1_files_give_their_hex() {
    assert_eq!(
        sha1(&format!("{}\n", JAR_SHA1.to_uppercase())).as_deref(),
        Some(JAR_SHA1)
    );
    assert_eq!(
        sha1(&format!("{JAR_SHA1}  app-1.0.jar")).as_deref(),
        Some(JAR_SHA1)
    );
    assert_eq!(sha1("<html>"), None);
    assert_eq!(sha1(""), None);
}

#[test]
fn a_listing_gives_its_direct_child_folders() {
    let listing = Url::parse("https://repo.example/maven2/org/example/").unwrap();
    let html = r#"<a href="../">../</a><a href="app/">app/</a>
        <a href="https://repo.example/maven2/org/example/lib/">lib/</a>
        <a href="https://other.example/maven2/org/example/x/">x/</a>
        <a href="maven-metadata.xml">maven-metadata.xml</a><a href="?C=N;O=D">Name</a>
        <a href="deep/er/">deep/er/</a><a href="app/">app/</a>"#;
    assert_eq!(children(html, &listing), ["app", "lib"]);
}

/// A repository with `org.example:app` 1.0 (JAR), 1.1 (POM only) and 1.2 (neither); a group
/// listing that links `app/` and the sub-group `sub/`. Logs each path.
async fn repository(listing: bool) -> (Maven, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);
    let router = Router::new().fallback(move |request: Request| {
        let path = request.uri().path().to_owned();
        seen.lock().unwrap().push(path.clone());
        async move {
            let body = match path.as_str() {
                "/m2/org/example/" if listing => {
                    return ([("content-type", "text/html")], r#"<a href="app/">app/</a><a href="sub/">sub/</a>"#)
                        .into_response();
                }
                "/m2/org/example/app/maven-metadata.xml" => {
                    "<metadata><versions><version>1.0</version><version>1.1</version><version>1.2</version></versions></metadata>".to_owned()
                }
                "/m2/org/example/app/1.0/app-1.0.jar.sha1" => JAR_SHA1.to_owned(),
                "/m2/org/example/app/1.1/app-1.1.pom.sha1" => format!("{POM_SHA1} app-1.1.pom"),
                _ => return StatusCode::NOT_FOUND.into_response(),
            };
            body.into_response()
        }
    });
    let base = serve(router).await;
    (opened(base.join("/m2").unwrap()), log)
}

#[tokio::test]
async fn versions_take_the_jar_else_the_pom_checksum() {
    let (maven, log) = repository(true).await;
    let items = maven
        .items("org.example:app", &Known::new())
        .await
        .unwrap()
        .unwrap();
    let found: Vec<_> = items
        .iter()
        .map(|item| (item.version.as_deref().unwrap(), item.digest.as_str()))
        .collect();
    let (jar, pom) = (format!("sha1:{JAR_SHA1}"), format!("sha1:{POM_SHA1}"));
    assert_eq!(found, [("1.0", jar.as_str()), ("1.1", pom.as_str())]);
    let located = maven.locate("org.example:app", "1.1", &pom).await.unwrap();
    assert_eq!(located.format, Format::Pom);
    assert!(
        located
            .url
            .path()
            .ends_with("/m2/org/example/app/1.1/app-1.1.pom")
    );
    let located = maven.locate("org.example:app", "1.0", &jar).await.unwrap();
    assert_eq!(located.format, Format::Jar);
    assert!(maven.locate("org.example:app", "1.0", &pom).await.is_err());

    // A known version is not measured again.
    log.lock().unwrap().clear();
    let known = Known::from([("1.0".to_owned(), jar.clone()), ("1.1".to_owned(), pom)]);
    maven.items("org.example:app", &known).await.unwrap();
    let asked = log.lock().unwrap().clone();
    assert!(
        asked
            .iter()
            .all(|path| !path.contains("/1.0/") && !path.contains("/1.1/")),
        "{asked:?}"
    );
    assert!(
        maven
            .items("org.example:none", &known)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_group_lists_its_folders_and_needs_a_listing() {
    let (maven, _) = repository(true).await;
    let entries = vec!["org.example".to_owned(), "org.other:x".to_owned()];
    let page = maven.next_page(&entries, &Cursor::default()).await.unwrap();
    assert_eq!(page.repositories, ["org.example:app", "org.example:sub"]);
    assert!(!page.listed);
    assert_eq!(page.next.map(|next| next.entry), Some(1));
    // The sub-group folder has no metadata: it is skipped, not missing.
    assert!(
        maven
            .items("org.example:sub", &Known::new())
            .await
            .unwrap()
            .is_none()
    );

    let (maven, _) = repository(false).await;
    let failure = maven.test(&entries[..1]).await.unwrap_err();
    assert_eq!(failure.code, FailureCode::NoCatalog, "{failure:?}");
    let failure = maven
        .test(&["org.example:none".to_owned()])
        .await
        .unwrap_err();
    assert_eq!(failure.code, FailureCode::NotFound);
}

#[tokio::test]
async fn a_page_without_folders_is_no_listing_and_a_bad_sha1_skips_its_version() {
    let router = Router::new().fallback(|request: Request| async move {
        match request.uri().path() {
            "/m2/org/json/" => ([("content-type", "application/json")], "[]").into_response(),
            "/m2/org/signin/" => {
                ([("content-type", "text/html")], "<html>Sign in</html>").into_response()
            }
            "/m2/org/example/app/maven-metadata.xml" => {
                "<metadata><versions><version>1.0</version><version>1.1</version></versions></metadata>"
                    .into_response()
            }
            "/m2/org/example/app/1.0/app-1.0.jar.sha1" => "SHA1(app-1.0.jar)= ".into_response(),
            "/m2/org/example/app/1.1/app-1.1.jar.sha1" => JAR_SHA1.into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    });
    let maven = opened(serve(router).await.join("/m2").unwrap());
    for group in ["org.json", "org.signin"] {
        let failure = maven.test(&[group.to_owned()]).await.unwrap_err();
        assert_eq!(failure.code, FailureCode::NoCatalog, "{group}: {failure:?}");
    }
    let items = maven
        .items("org.example:app", &Known::new())
        .await
        .unwrap()
        .unwrap();
    let found: Vec<_> = items
        .iter()
        .filter_map(|item| item.version.as_deref())
        .collect();
    assert_eq!(
        found,
        ["1.1"],
        "1.0's .sha1 is no SHA-1: skipped, not a failure"
    );
}

#[tokio::test]
async fn a_jar_is_syfts_file_and_a_pom_is_its_folders_pom_xml() {
    let (jar, pom) = (b"jar bytes".to_vec(), b"<project/>".to_vec());
    let sha = |body: &[u8]| {
        let hash = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY, body);
        format!("sha1:{}", hex::encode(hash))
    };
    let (jar_sha, pom_sha) = (sha(&jar), sha(&pom));
    let router = Router::new().fallback(move |request: Request| {
        let (jar, pom) = (jar.clone(), pom.clone());
        async move {
            match request.uri().path() {
                "/m2/org/example/app/1.0/app-1.0.jar" => jar.into_response(),
                "/m2/org/example/app/1.1/app-1.1.pom" => pom.into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        }
    });
    let maven = opened(serve(router).await.join("/m2").unwrap());
    let base = maven.feed().at("org/example/app/");
    let run =
        crate::tools::RunFolder::create(&std::env::temp_dir(), "armoury-maven-test-").unwrap();
    let located = Located {
        url: base.join("1.0/app-1.0.jar").unwrap(),
        format: Format::Jar,
    };
    let (reference, caveats) = super::super::fetch(maven.feed(), located, &jar_sha, run.path())
        .await
        .unwrap();
    let file = run.path().join("app-1.0.jar");
    assert_eq!(
        reference,
        format!("file:{}", file.display()),
        "a JAR is not unpacked"
    );
    assert_eq!(caveats, ["no_lock_file"]);

    let run =
        crate::tools::RunFolder::create(&std::env::temp_dir(), "armoury-maven-test-").unwrap();
    let located = Located {
        url: base.join("1.1/app-1.1.pom").unwrap(),
        format: Format::Pom,
    };
    let (reference, _) = super::super::fetch(maven.feed(), located, &pom_sha, run.path())
        .await
        .unwrap();
    let source = run.path().join("source");
    assert_eq!(reference, format!("dir:{}", source.display()));
    assert_eq!(
        std::fs::read(source.join("pom.xml")).unwrap(),
        b"<project/>"
    );
}
