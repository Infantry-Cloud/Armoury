//! Story 2.7 feed tests (`test-db` step, served binary, the file feed stub, the S3 stub and a fake
//! Grype): Maven, Cargo and Go feeds are tested and saved as npm and PyPI feeds are, and their
//! filtered versions are fetched, checked, SBOM'd by the pinned Syft and scanned. A version
//! published later is in `feed_onboarding.rs`.

use crate::blackbox::{
    Server, TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, TEST, basic},
    database::Store,
    feed_archives::{crate_file, go_zip, jar, pom},
    feed_stub::Logged,
    feeds::{artifact, feed, sbom_of, sbomd_and_scanned, served},
    file_feed::{FileFeed, MavenFile},
    onboarding::{artifact_appears, every_ten_seconds, more_enumerations},
    sbom::syft_binary,
    scan::{FakeGrype, fake_syft},
    secret,
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_scalar};

/// The artifacts of the store.
async fn artifacts(sql: &mut PgConnection) -> TestResult<i64> {
    Ok(query_scalar("SELECT count(*) FROM inventory.artifacts")
        .fetch_one(sql)
        .await?)
}

/// After the SBOMs, `paths` are asked for no more in two more runs: known versions are reused.
async fn not_measured_again(sql: &mut PgConnection, stub: &FileFeed, paths: &[&str]) -> TestResult {
    let before: Vec<usize> = paths.iter().map(|path| stub.asked(path)).collect();
    assert!(
        before.iter().all(|count| *count > 0),
        "{paths:?} {before:?}"
    );
    more_enumerations(sql, 2).await?;
    let after: Vec<usize> = paths.iter().map(|path| stub.asked(path)).collect();
    assert_eq!(
        before, after,
        "a known version is measured again: {paths:?}"
    );
    Ok(())
}

/// Creates the feed connection and waits for its first run; gives its ID and versions found.
fn connected(server: &Server, admin: &str, body: &Value) -> TestResult<(String, Value)> {
    let id = server.create_connection(admin, body)?;
    let connection = server.wait_for_status(admin, &id, "ok")?;
    Ok((id, connection["images_found"].clone()))
}

#[sqlx::test(migrations = false)]
async fn maven_cargo_and_go_feeds_are_tested_and_saved(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedkinds").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let stub = FileFeed::start(Some(("reader", &password)))?;
    stub.publish_maven(
        "org.example",
        "app",
        "1.0",
        MavenFile::Jar(jar("org.example", "app", "1.0")?),
    );
    stub.publish_cargo("time", "0.1.43", crate_file("time", "0.1.43", None)?);
    stub.publish_go(
        "example.com/App",
        "v1.0.0",
        go_zip("example.com/App", "v1.0.0", &[])?,
    );
    let credentials = || basic("reader", &password);
    let feeds = [
        (
            "maven",
            stub.maven_url(),
            "org.example:app",
            "org/example",
            "org.example:none",
        ),
        ("cargo", stub.cargo_url(), "time", "a.b", "none"),
        (
            "go",
            stub.go_url(),
            "example.com/App",
            "example.com/",
            "example.com/none",
        ),
    ];
    for (kind, url, entry, bad, unknown) in feeds {
        let url = url.as_str();
        let response = server.json_call(
            &admin,
            "POST",
            CONNECTIONS,
            &feed(kind, url, &[bad], credentials()),
        )?;
        assert_eq!(response.status, 400, "{kind} {bad}: {}", response.body);
        let response = server.json_call(
            &admin,
            "POST",
            TEST,
            &feed(kind, url, &[unknown], credentials()),
        )?;
        assert_eq!(
            response.json()?["code"],
            "not_found",
            "{kind}: {}",
            response.body
        );
        let wrong = feed(kind, url, &[entry], basic("reader", &secret()));
        let response = server.json_call(&admin, "POST", TEST, &wrong)?;
        assert_eq!(
            response.json()?["code"],
            "unauthorized",
            "{kind}: {}",
            response.body
        );
        let created = server.json_call(
            &admin,
            "POST",
            CONNECTIONS,
            &feed(kind, url, &[entry], credentials()),
        )?;
        assert_eq!(created.status, 201, "{kind}: {}", created.body);
        assert_eq!(created.json()?["kind"], kind);
        let id = created.json()?["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let connection = server.wait_for_status(&admin, &id, "ok")?;
        assert_eq!(connection["images_found"], 1, "{kind}: {connection}");
    }
    let mut sql = store.sql().await?;
    let kinds: Vec<String> = query_scalar(
        "SELECT payload->>'kind' FROM evidence.ledger WHERE entry_type = 'connection.created' ORDER BY 1",
    )
    .fetch_all(&mut sql)
    .await?;
    assert_eq!(kinds, ["cargo", "go", "maven"]);
    let ecosystems: Vec<String> =
        query_scalar("SELECT ecosystem FROM inventory.artifacts ORDER BY 1")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(ecosystems, ["cargo", "go", "maven"]);
    assert_log_holds_none(&server, &[&password], "Maven, Cargo and Go feeds");

    // A group needs the repository's folder listing.
    stub.without_listing();
    let group = feed("maven", &stub.maven_url(), &["org.example"], credentials());
    let response = server.json_call(&admin, "POST", CONNECTIONS, &group)?;
    assert_eq!(response.status, 422, "{}", response.body);
    assert_eq!(
        response.json()?["error"]["details"]["test"]["code"],
        "no_catalog"
    );
    let authorized: Vec<Logged> = stub.requests();
    assert!(
        authorized.iter().any(|logged| logged.authorized),
        "{authorized:?}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn maven_versions_are_fetched_checked_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedmaven").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft_binary()?, &grype, every_ten_seconds())?;
    let admin = store.session_for("admin").await?;
    let stub = FileFeed::start(None)?;
    let with_jar = stub.publish_maven(
        "org.example",
        "app",
        "1.0",
        MavenFile::Jar(jar("org.example", "app", "1.0")?),
    );
    let pom_only = stub.publish_maven(
        "org.example",
        "app",
        "1.1",
        MavenFile::Pom(pom("org.example", "app", "1.1")),
    );
    let snapshot = jar("org.example", "app", "2.0-SNAPSHOT")?;
    stub.publish_maven(
        "org.example",
        "app",
        "2.0-SNAPSHOT",
        MavenFile::Jar(snapshot),
    );
    // A sub-group is a folder of the listing without metadata; another group is outside the filter.
    stub.publish_maven(
        "org.example.sub",
        "x",
        "1.0",
        MavenFile::Jar(jar("org.example.sub", "x", "1.0")?),
    );
    stub.publish_maven(
        "org.other",
        "y",
        "1.0",
        MavenFile::Jar(jar("org.other", "y", "1.0")?),
    );
    let body = feed("maven", &stub.maven_url(), &["org.example"], Value::Null);
    let (_, found) = connected(&server, &admin, &body)?;
    assert_eq!(found, 2, "the snapshot is skipped");
    let mut sql = store.sql().await?;
    for (version, digest) in [("1.0", &with_jar), ("1.1", &pom_only)] {
        let id = artifact_appears(&mut sql, digest).await?;
        assert!(digest.starts_with("sha1:"));
        assert_eq!(
            artifact(&mut sql, &id).await?,
            format!("package maven org.example:app {version}")
        );
        sbomd_and_scanned(&mut sql, &server, &id).await?;
        let (caveats, purls, entry) = sbom_of(&mut sql, &id).await?;
        assert_eq!(caveats, ["no_lock_file"], "{version}");
        assert_eq!(entry, json!(["no_lock_file"]));
        assert_eq!(
            purls,
            [format!("pkg:maven/org.example/app@{version}")],
            "{version}"
        );
    }
    assert_eq!(artifacts(&mut sql).await?, 2);
    let paths = [
        "/maven2/org/example/app/1.0/app-1.0.jar.sha1",
        "/maven2/org/example/app/1.1/app-1.1.pom.sha1",
    ];
    not_measured_again(&mut sql, &stub, &paths).await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn cargo_versions_are_fetched_checked_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedcargo").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft_binary()?, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let stub = FileFeed::start(None)?;
    let locked = stub.publish_cargo(
        "app",
        "1.0.0",
        crate_file("app", "1.0.0", Some(&[("time", "0.1.43")]))?,
    );
    let old = stub.publish_cargo("app", "0.9.0", crate_file("app", "0.9.0", None)?);
    stub.publish_cargo("other", "1.0.0", crate_file("other", "1.0.0", None)?);
    let body = feed("cargo", &stub.cargo_url(), &["App"], Value::Null);
    let (id, found) = connected(&server, &admin, &body)?;
    assert_eq!(found, 2);
    let saved = server.connection(&admin, &id)?;
    assert_eq!(saved["repositories"], json!(["app"]), "stored lower case");
    let mut sql = store.sql().await?;
    // Syft lists `app` of a Cargo.lock without a purl and nothing without one: Armoury supplies it.
    let cases = [
        (
            "1.0.0",
            &locked,
            Vec::<String>::new(),
            vec!["pkg:cargo/app@1.0.0", "pkg:cargo/time@0.1.43"],
        ),
        (
            "0.9.0",
            &old,
            vec!["no_lock_file".to_owned()],
            vec!["pkg:cargo/app@0.9.0"],
        ),
    ];
    for (version, digest, expected_caveats, expected_purls) in cases {
        let id = artifact_appears(&mut sql, digest).await?;
        assert_eq!(
            artifact(&mut sql, &id).await?,
            format!("package cargo app {version}")
        );
        sbomd_and_scanned(&mut sql, &server, &id).await?;
        let (caveats, purls, _) = sbom_of(&mut sql, &id).await?;
        assert_eq!(caveats, expected_caveats, "{version}");
        assert_eq!(
            purls, expected_purls,
            "{version}: the crate itself is in its SBOM once, also without Cargo.lock"
        );
    }
    assert_eq!(artifacts(&mut sql).await?, 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn go_versions_are_fetched_checked_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedgo").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft_binary()?, &grype, every_ten_seconds())?;
    let admin = store.session_for("admin").await?;
    let stub = FileFeed::start(None)?;
    let requires = [("golang.org/x/text", "v0.3.5")];
    let mut digests = Vec::new();
    for version in ["v1.0.0", "v1.1.0"] {
        let zip = go_zip("example.com/App", version, &requires)?;
        digests.push((version, stub.publish_go("example.com/App", version, zip)));
    }
    stub.publish_go(
        "example.com/other",
        "v1.0.0",
        go_zip("example.com/other", "v1.0.0", &[])?,
    );
    let body = feed("go", &stub.go_url(), &["example.com/App"], Value::Null);
    let (_, found) = connected(&server, &admin, &body)?;
    assert_eq!(found, 2);
    let mut sql = store.sql().await?;
    for (version, digest) in &digests {
        let id = artifact_appears(&mut sql, digest).await?;
        assert_eq!(
            artifact(&mut sql, &id).await?,
            format!("package go example.com/App {version}")
        );
        sbomd_and_scanned(&mut sql, &server, &id).await?;
        let (caveats, purls, _) = sbom_of(&mut sql, &id).await?;
        assert!(
            caveats.is_empty(),
            "go.mod pins the requirements: {caveats:?}"
        );
        let module = format!("pkg:golang/example.com/App@{version}");
        assert_eq!(
            purls,
            [module.as_str(), "pkg:golang/golang.org/x/text@v0.3.5"],
            "the module itself, in its own case, and its requirement"
        );
    }
    assert_eq!(artifacts(&mut sql).await?, 2);
    let paths = [
        "/go/example.com/!app/@v/v1.0.0.zip",
        "/go/example.com/!app/@v/v1.1.0.zip",
    ];
    not_measured_again(&mut sql, &stub, &paths).await?;
    assert_eq!(
        stub.asked("/go/example.com/other/@v/list"),
        0,
        "outside the filter"
    );
    Ok(())
}
