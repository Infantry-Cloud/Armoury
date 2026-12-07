//! Connection input checks: registry names, URL, mode and auth agreement, feeds, credentials.

use super::*;

fn input(url: &str, auth_type: AuthType, mode: DiscoveryMode) -> models::ConnectionInput {
    models::ConnectionInput::new(url.to_owned(), auth_type, mode)
}

#[test]
fn repository_names_follow_the_distribution_spec() {
    for good in ["a", "team/app", "a.b_c__d---e/x9", "stefanprodan/podinfo"] {
        assert!(repository_name(good), "{good}");
    }
    for bad in [
        "", "Team", "a//b", "-a", "a-", "a..b", "a._b", "a___b", "a b", "a/",
    ] {
        assert!(!repository_name(bad), "{bad}");
    }
    assert!(list_entry("team/") && !list_entry("/"));
}

#[test]
fn the_url_mode_and_auth_type_must_agree() {
    let ok = |url, auth, mode| target(&input(url, auth, mode)).is_ok();
    assert!(ok(
        "https://registry.example",
        AuthType::Basic,
        DiscoveryMode::Catalog
    ));
    assert!(!ok(
        "ftp://registry.example",
        AuthType::Basic,
        DiscoveryMode::Catalog
    ));
    assert!(!ok(
        "https://user:pw@registry.example",
        AuthType::Basic,
        DiscoveryMode::Catalog
    ));
    assert!(!ok(
        "https://registry.example/team",
        AuthType::Basic,
        DiscoveryMode::Catalog
    ));
    assert!(!ok(
        "https://registry.example",
        AuthType::Basic,
        DiscoveryMode::Provider
    ));
    assert!(!ok(
        "https://registry.example",
        AuthType::Aws,
        DiscoveryMode::Catalog
    ));
    let ecr = "https://123456789012.dkr.ecr.eu-west-1.amazonaws.com";
    assert!(ok(ecr, AuthType::Aws, DiscoveryMode::Provider));
    assert!(!ok(ecr, AuthType::Basic, DiscoveryMode::Provider));
    let artifact_registry = "https://europe-docker.pkg.dev/project/images";
    assert!(ok(
        artifact_registry,
        AuthType::Google,
        DiscoveryMode::Provider
    ));
    assert!(ok(
        "https://docker.io/library",
        AuthType::Anonymous,
        DiscoveryMode::Provider
    ));
    let mut list = input(
        "https://registry.example",
        AuthType::Anonymous,
        DiscoveryMode::RepositoryList,
    );
    assert!(target(&list).is_err(), "an empty list");
    list.repositories = Some(vec!["team/".to_owned(), "app".to_owned()]);
    assert!(target(&list).is_ok());
    list.repositories = Some(vec!["app".to_owned(); MAX_REPOSITORIES + 1]);
    assert!(target(&list).is_err(), "too many entries");
}

#[test]
fn credentials_keep_only_the_fields_of_their_type() {
    let mut basic = input(
        "https://registry.example",
        AuthType::Basic,
        DiscoveryMode::Catalog,
    );
    assert_eq!(credentials(&basic), Ok(Supplied::Keep));
    let mut given = models::Credentials::new();
    given.username = Some("reader".to_owned());
    given.access_key_id = Some("ignored".to_owned());
    basic.credentials = Some(given.clone());
    assert!(credentials(&basic).is_err(), "no password");
    given.password = Some("token".to_owned());
    basic.credentials = Some(given);
    let Ok(Supplied::New(kept)) = credentials(&basic) else {
        panic!("complete basic credentials");
    };
    assert_eq!(kept.access_key_id, None);
    assert_eq!(format!("{kept:?}"), "Credentials { <redacted> }");
}

#[test]
fn feed_inputs_follow_their_ecosystem() {
    let feed = |kind, url: &str, auth, mode, entries: &[&str]| {
        let mut body = input(url, auth, mode);
        body.kind = Some(kind);
        body.repositories = Some(entries.iter().map(|entry| (*entry).to_owned()).collect());
        target(&body)
    };
    let list = DiscoveryMode::RepositoryList;
    let npm = feed(
        ConnectionKind::Npm,
        "https://nexus.example/repository/npm/",
        AuthType::Basic,
        list,
        &["left-pad", "@team/"],
    )
    .unwrap();
    assert_eq!(
        (npm.kind, npm.provider),
        (ConnectionKind::Npm, None),
        "a path is allowed"
    );
    assert!(
        feed(
            ConnectionKind::Pypi,
            "https://pypi.org/simple",
            AuthType::Anonymous,
            list,
            &["six"]
        )
        .is_ok()
    );
    // A Docker Hub URL is no provider for a feed.
    let hub = feed(
        ConnectionKind::Npm,
        "https://docker.io/library",
        AuthType::Anonymous,
        list,
        &["a"],
    );
    assert!(hub.is_ok_and(|target| target.provider.is_none()));
    for (kind, url, auth, mode, entries) in [
        (
            ConnectionKind::Npm,
            "https://r.example",
            AuthType::Anonymous,
            DiscoveryMode::Catalog,
            &["a"][..],
        ),
        (
            ConnectionKind::Npm,
            "https://r.example",
            AuthType::Aws,
            list,
            &["a"],
        ),
        (
            ConnectionKind::Npm,
            "https://r.example",
            AuthType::Anonymous,
            list,
            &[],
        ),
        (
            ConnectionKind::Npm,
            "https://r.example",
            AuthType::Anonymous,
            list,
            &["team/"],
        ),
        (
            ConnectionKind::Pypi,
            "https://r.example",
            AuthType::Anonymous,
            list,
            &["@team/"],
        ),
        (
            ConnectionKind::Pypi,
            "",
            AuthType::Anonymous,
            list,
            &["six"],
        ),
        (
            ConnectionKind::Pypi,
            "https://u:p@r.example/simple",
            AuthType::Basic,
            list,
            &["six"],
        ),
    ] {
        assert!(
            feed(kind, url, auth, mode, entries).is_err(),
            "{kind} {url} {auth} {mode} {entries:?}"
        );
    }
    assert_eq!(
        target(&input(
            "https://r.example",
            AuthType::Anonymous,
            DiscoveryMode::Catalog
        ))
        .unwrap()
        .kind,
        ConnectionKind::Registry,
        "registry when omitted"
    );
}

#[test]
fn pypi_entries_are_stored_normalised_and_once() {
    let feed = |kind, entries: &[&str]| {
        let mut body = input(
            "https://pypi.example/simple",
            AuthType::Anonymous,
            DiscoveryMode::RepositoryList,
        );
        body.kind = Some(kind);
        body.repositories = Some(entries.iter().map(|entry| (*entry).to_owned()).collect());
        target(&body)
    };
    let pypi = feed(ConnectionKind::Pypi, &["Six", "Zope.Interface"]).unwrap();
    assert_eq!(pypi.repositories, ["six", "zope-interface"]);
    let twice = feed(ConnectionKind::Pypi, &["Six", "six"]).unwrap_err();
    assert!(
        twice.contains("\"six\" is listed more than once"),
        "{twice}"
    );
    assert!(feed(ConnectionKind::Npm, &["a", "a"]).is_err());
    assert_eq!(
        feed(ConnectionKind::Npm, &["JSONStream"])
            .unwrap()
            .repositories,
        ["JSONStream"],
        "npm names are kept as typed"
    );
}

/// The stored entries of a feed of `kind` at `url`, or the reason for a 400.
fn feed_entries(kind: ConnectionKind, url: &str, entries: &[&str]) -> Result<Vec<String>, String> {
    let mut body = input(url, AuthType::Basic, DiscoveryMode::RepositoryList);
    body.kind = Some(kind);
    body.repositories = Some(entries.iter().map(|entry| (*entry).to_owned()).collect());
    target(&body).map(|target| target.repositories)
}

#[test]
fn maven_entries_follow_their_rules() {
    let url = "https://repo1.maven.org/maven2";
    let kept = feed_entries(
        ConnectionKind::Maven,
        url,
        &["org.apache.logging.log4j:log4j-core", "org.example"],
    );
    assert_eq!(
        kept.unwrap(),
        ["org.apache.logging.log4j:log4j-core", "org.example"]
    );
    for bad in ["org.example:", "org/example", "left-pad@1", "@team/"] {
        assert!(
            feed_entries(ConnectionKind::Maven, url, &[bad]).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn cargo_entries_follow_their_rules() {
    let url = "https://index.crates.io";
    let kept = feed_entries(ConnectionKind::Cargo, url, &["Inflector", "time"]);
    assert_eq!(kept.unwrap(), ["inflector", "time"], "stored lower case");
    let twice = feed_entries(ConnectionKind::Cargo, url, &["Time", "time"]).unwrap_err();
    assert!(twice.contains("more than once"), "{twice}");
    for bad in ["1abc", "a.b", "@team/"] {
        assert!(
            feed_entries(ConnectionKind::Cargo, url, &[bad]).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn go_entries_follow_their_rules() {
    let url = "https://proxy.golang.org";
    let kept = feed_entries(
        ConnectionKind::Go,
        url,
        &["example.com/App", "golang.org/x/text"],
    );
    assert_eq!(
        kept.unwrap(),
        ["example.com/App", "golang.org/x/text"],
        "kept as typed"
    );
    for bad in ["golang.org/x/", "text", "golang.org/x/text@v0.3.5"] {
        assert!(
            feed_entries(ConnectionKind::Go, url, &[bad]).is_err(),
            "no prefix: {bad}"
        );
    }
    let mut catalog = input(url, AuthType::Anonymous, DiscoveryMode::Catalog);
    catalog.kind = Some(ConnectionKind::Go);
    catalog.repositories = Some(vec!["golang.org/x/text".to_owned()]);
    assert!(target(&catalog).is_err(), "repository-list mode only");
}
