//! Go tests: module paths, case escaping, version lists, and the zip hashed once per version
//! against a stub proxy that answers 410 for a module it does not have.

use std::sync::{Arc, Mutex};

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode};
use axum::{Router, extract::Request, http::StatusCode, response::IntoResponse};

use super::*;
use crate::inventory::{Credentials, Target, stub_server::serve};

#[test]
fn module_paths_follow_go_rules() {
    for good in [
        "golang.org/x/text",
        "example.com/App",
        "github.com/a/b/v2",
        "gopkg.in/yaml.v3",
    ] {
        assert!(entry(good), "{good}");
    }
    for bad in [
        "",
        "text",
        "Example.com/app",
        "example.com/",
        "example.com//a",
        "example.com/.a",
        "example.com/a b",
        "-x.com/a",
        "example.com/a@v1",
    ] {
        assert!(!entry(bad), "{bad}");
    }
}

#[test]
fn upper_case_is_escaped() {
    assert_eq!(escape("example.com/App"), "example.com/!app");
    assert_eq!(
        escape("github.com/BurntSushi/toml"),
        "github.com/!burnt!sushi/toml"
    );
    assert_eq!(escape("v1.0.0-RC1"), "v1.0.0-!r!c1");
}

#[test]
fn list_lines_are_versions() {
    assert_eq!(
        versions("v1.0.0\n\nv1.1.0 \nlatest\nv/../x\n"),
        ["v1.0.0", "v1.1.0"]
    );
}

#[tokio::test]
async fn zips_are_hashed_once_and_410_is_not_found() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);
    let router = Router::new().fallback(move |request: Request| {
        let path = request.uri().path().to_owned();
        seen.lock().unwrap().push(path.clone());
        async move {
            match path.as_str() {
                "/example.com/!app/@v/list" => "v1.0.0\nv1.1.0\nv1.2.0\n".into_response(),
                "/example.com/!app/@v/v1.0.0.zip" => b"zip one".to_vec().into_response(),
                "/example.com/!app/@v/v1.1.0.zip" => b"zip two".to_vec().into_response(),
                _ => StatusCode::GONE.into_response(),
            }
        }
    });
    let base = serve(router).await;
    let target = Target {
        kind: ConnectionKind::Go,
        url: base,
        auth_type: AuthType::Anonymous,
        mode: DiscoveryMode::RepositoryList,
        provider: None,
        repositories: vec!["example.com/App".to_owned()],
    };
    let go = Go::new(Feed::new(
        &target,
        &Credentials::default(),
        reqwest::Client::new(),
    ));
    let known = Known::from([("v1.0.0".to_owned(), "sha256:recorded".to_owned())]);
    let items = go.items("example.com/App", &known).await.unwrap().unwrap();
    let sha = hex::encode(aws_lc_rs::digest::digest(
        &aws_lc_rs::digest::SHA256,
        b"zip two",
    ));
    let found: Vec<_> = items
        .iter()
        .map(|item| (item.version.clone().unwrap(), item.digest.clone()))
        .collect();
    assert_eq!(
        found,
        [
            ("v1.0.0".to_owned(), "sha256:recorded".to_owned()),
            ("v1.1.0".to_owned(), format!("sha256:{sha}"))
        ]
    );
    let asked = log.lock().unwrap().clone();
    assert_eq!(
        asked,
        [
            "/example.com/!app/@v/list",
            "/example.com/!app/@v/v1.1.0.zip",
            "/example.com/!app/@v/v1.2.0.zip"
        ],
        "v1.2.0 is listed, its zip is gone: left out, not a failure"
    );
    assert!(
        go.items("example.com/gone", &known)
            .await
            .unwrap()
            .is_none()
    );
    let failure = go.test(&["example.com/gone".to_owned()]).await.unwrap_err();
    assert_eq!(failure.code, FailureCode::NotFound);
    assert_eq!(
        go.locate("example.com/App", "v1.1.0").url.path(),
        "/example.com/!app/@v/v1.1.0.zip"
    );
}

#[test]
fn the_published_module_is_named_as_syft_names_a_required_module() {
    // Syft 1.57.2 on a go.mod: `go-module`, the whole path with its capitals (Grype matches the
    // name without regard to case, and not the proxy's `!` form), `+` of a version encoded.
    let text = Go::published("golang.org/x/text", "v0.3.5");
    assert_eq!(text.name, "golang.org/x/text");
    assert_eq!(text.version, "v0.3.5");
    assert_eq!(text.package_type, "go-module");
    assert_eq!(text.purl, "pkg:golang/golang.org/x/text@v0.3.5");
    for (module, version, purl) in [
        (
            "github.com/BurntSushi/toml",
            "v1.0.0",
            "pkg:golang/github.com/BurntSushi/toml@v1.0.0",
        ),
        (
            "github.com/Azure/azure-sdk-for-go/sdk/azcore",
            "v1.2.3",
            "pkg:golang/github.com/Azure/azure-sdk-for-go/sdk/azcore@v1.2.3",
        ),
        (
            "github.com/docker/docker",
            "v20.10.7+incompatible",
            "pkg:golang/github.com/docker/docker@v20.10.7%2Bincompatible",
        ),
        (
            "example.com/a_b/c~d/E.f/g-h",
            "v0.0.0-20210101000000-abcdefabcdef",
            "pkg:golang/example.com/a_b/c~d/E.f/g-h@v0.0.0-20210101000000-abcdefabcdef",
        ),
        ("rsc.io", "v1.0.0", "pkg:golang/rsc.io@v1.0.0"),
    ] {
        let published = Go::published(module, version);
        assert_eq!(published.purl, purl);
        assert_eq!(
            published.name, module,
            "the name is the module path, not escaped"
        );
    }
}
