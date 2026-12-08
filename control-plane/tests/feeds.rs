//! Story 2.6 package feed tests (`test-db` step, served binary, the feed stub, the S3 stub and a fake
//! Grype): an npm or PyPI feed is tested, sealed and saved like a registry, and its filtered
//! versions are fetched, checked, unpacked, SBOM'd by the pinned Syft and scanned. A version
//! published later is in `feed_onboarding.rs`.

use crate::blackbox::{
    Server, TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, TEST, basic},
    database::Store,
    feed_archives::{sdist, wheel},
    feed_stub::FeedStub,
    feeds::{artifact, feed, sbom_of, sbomd_and_scanned, served},
    onboarding::artifact_appears,
    sbom::{sbom_becomes, syft_binary},
    scan::{FakeGrype, fake_syft},
    secret,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query_scalar};

/// Rows of `table`, in their text form, that contain `value`.
async fn rows_holding(sql: &mut PgConnection, table: &str, value: &str) -> TestResult<i64> {
    let statement =
        format!("SELECT count(*) FROM {table} AS row WHERE row::text LIKE '%' || $1 || '%'");
    Ok(query_scalar(AssertSqlSafe(statement))
        .bind(value)
        .fetch_one(sql)
        .await?)
}

/// What differs by kind in the Basic credential test.
struct BasicFeed<'a> {
    kind: &'a str,
    /// Another kind: the edit to it is refused.
    other_kind: &'a str,
    url: &'a str,
    /// The one package of the filter, and a name the feed does not have.
    entry: &'a str,
    unknown: &'a str,
    /// The digest of the one published version.
    digest: &'a str,
}

/// A feed behind Basic: a wrong password saves nothing, the right one is sealed and saved, and no
/// plaintext column, ledger entry, response or log holds it. Shared by the npm and PyPI tests.
async fn tested_sealed_and_saved(
    store: &Store,
    server: &Server,
    stub: &FeedStub,
    password: &str,
    case: &BasicFeed<'_>,
) -> TestResult {
    let BasicFeed { kind, url, .. } = *case;
    let admin = store.session_for("admin").await?;
    let mut sql = store.sql().await?;

    // A wrong password fails the test and saves nothing.
    let wrong = feed(kind, url, &[case.entry], basic("reader", &secret()));
    let response = server.json_call(&admin, "POST", CONNECTIONS, &wrong)?;
    assert_eq!(response.status, 422, "{kind}: {}", response.body);
    assert_eq!(
        response.json()?["error"]["details"]["test"]["code"],
        "unauthorized"
    );
    let saved: i64 = query_scalar("SELECT count(*) FROM inventory.connections")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(saved, 0, "{kind}: a refused password saves no connection");
    // An unknown name fails the test; a feed has no default URL.
    let unknown = feed(kind, url, &[case.unknown], basic("reader", password));
    let response = server.json_call(&admin, "POST", TEST, &unknown)?;
    assert_eq!(response.json()?["code"], "not_found", "{}", response.body);
    let no_url = feed(kind, "", &[case.entry], Value::Null);
    assert_eq!(
        server
            .json_call(&admin, "POST", CONNECTIONS, &no_url)?
            .status,
        400
    );

    let right = feed(kind, url, &[case.entry], basic("reader", password));
    let created = server.json_call(&admin, "POST", CONNECTIONS, &right)?;
    assert_eq!(created.status, 201, "{kind}: {}", created.body);
    let saved = created.json()?;
    assert_eq!(saved["kind"], kind);
    let id = saved["id"].as_str().unwrap_or_default().to_owned();
    let connection = server.wait_for_status(&admin, &id, "ok")?;
    assert_eq!(connection["images_found"], 1, "one version found");
    let listed = server.json_call(&admin, "GET", CONNECTIONS, &Value::Null)?;
    for answer in [&created, &listed] {
        assert!(
            !answer.body.contains(password) && !answer.body.contains("credentials"),
            "{kind}: an answer holds the password or a credentials field"
        );
    }

    // Sealed: no table or ledger entry holds the password; the ledger names the kind.
    for table in [
        "inventory.connections",
        "inventory.connections_history",
        "inventory.connection_credentials",
        "evidence.ledger",
    ] {
        assert_eq!(rows_holding(&mut sql, table, password).await?, 0, "{table}");
    }
    let sealed: i64 = query_scalar("SELECT count(*) FROM inventory.connection_credentials")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(sealed, 1, "{kind}: one sealed credential");
    let created_kind: Value = query_scalar(
        "SELECT payload->'kind' FROM evidence.ledger WHERE entry_type = 'connection.created'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(created_kind, kind);

    // The kind never changes.
    let other = feed(case.other_kind, url, &[case.entry], Value::Null);
    let response = server.json_call(&admin, "PUT", &format!("{CONNECTIONS}/{id}"), &other)?;
    assert_eq!(response.status, 400, "{}", response.body);
    assert!(response.body.contains("never changes"), "{}", response.body);

    // The archive on another origin is fetched without the credentials.
    let artifact_id = artifact_appears(&mut sql, case.digest).await?;
    assert!(
        sbom_becomes(&mut sql, &artifact_id, "done").await?,
        "{}",
        server.log()
    );
    let requests = stub.requests();
    let (files, feed_origin): (Vec<_>, Vec<_>) =
        requests.iter().partition(|logged| logged.origin == "files");
    assert!(
        !files.is_empty() && files.iter().all(|logged| !logged.authorized),
        "{requests:?}"
    );
    assert!(
        feed_origin.iter().any(|logged| logged.authorized),
        "{requests:?}"
    );
    assert_log_holds_none(server, &[password], kind);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_basic_npm_feed_is_tested_sealed_and_saved(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedbasic").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let password = secret();
    let stub = FeedStub::start(Some(("reader", &password)))?;
    let case = BasicFeed {
        kind: "npm",
        other_kind: "pypi",
        url: &stub.npm_url(),
        entry: "left-pad",
        unknown: "left-pd",
        digest: &stub.publish_npm("left-pad", "1.3.0")?,
    };
    tested_sealed_and_saved(&store, &server, &stub, &password, &case).await?;

    // A scope needs search; a mirror without it fails the test.
    stub.without_search();
    let scope = feed(
        "npm",
        &stub.npm_url(),
        &["@team/"],
        basic("reader", &password),
    );
    let admin = store.session_for("admin").await?;
    let response = server.json_call(&admin, "POST", TEST, &scope)?;
    assert_eq!(response.json()?["code"], "no_catalog", "{}", response.body);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_basic_pypi_feed_is_tested_sealed_and_saved(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "pypibasic").await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, Vec::new())?;
    let password = secret();
    let stub = FeedStub::start(Some(("reader", &password)))?;
    let case = BasicFeed {
        kind: "pypi",
        other_kind: "npm",
        url: &stub.pypi_url(),
        entry: "six",
        unknown: "sixx",
        digest: &stub.publish_pypi("six", wheel("six", "1.16.0")?),
    };
    tested_sealed_and_saved(&store, &server, &stub, &password, &case).await
}

#[sqlx::test(migrations = false)]
async fn npm_versions_are_fetched_checked_unpacked_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feednpm").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft_binary()?, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let stub = FeedStub::start(None)?;
    let mut wanted = Vec::new();
    for (name, version) in [
        ("left-pad", "1.3.0"),
        ("@team/app", "2.0.0"),
        ("@team/lib", "1.0.0"),
    ] {
        wanted.push((name, version, stub.publish_npm(name, version)?));
    }
    for (name, version) in [("other", "1.0.0"), ("@teamx/app", "1.0.0")] {
        stub.publish_npm(name, version)?;
    }
    let body = feed("npm", &stub.npm_url(), &["left-pad", "@team/"], Value::Null);
    let id = server.create_connection(&admin, &body)?;
    assert_eq!(
        server.wait_for_status(&admin, &id, "ok")?["images_found"],
        3
    );
    let mut sql = store.sql().await?;
    for (name, version, digest) in &wanted {
        let artifact_id = artifact_appears(&mut sql, digest).await?;
        let found = artifact(&mut sql, &artifact_id).await?;
        assert_eq!(found, format!("package npm {name} {version}"));
        sbomd_and_scanned(&mut sql, &server, &artifact_id).await?;
        let (caveats, purls, entry) = sbom_of(&mut sql, &artifact_id).await?;
        assert_eq!(caveats, ["no_lock_file"]);
        assert_eq!(entry, json!(["no_lock_file"]));
        let purl = format!("pkg:npm/{}@{version}", name.replace('@', "%40"));
        assert_eq!(purls, [purl], "Syft finds the package itself");
    }
    let total: i64 = query_scalar("SELECT count(*) FROM inventory.artifacts")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(total, 3, "nothing outside the filter");
    for logged in stub
        .requests()
        .iter()
        .filter(|logged| logged.origin == "feed")
    {
        let path = logged.target.split('?').next().unwrap_or_default();
        assert!(
            [
                "/npm/left-pad",
                "/npm/@team%2Fapp",
                "/npm/@team%2Flib",
                "/npm/-/v1/search"
            ]
            .contains(&path),
            "a request outside the filter: {logged:?}"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn pypi_versions_are_fetched_checked_unpacked_and_scanned(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedpypi").await?;
    let grype = FakeGrype::new()?;
    let server = served(&mut store, &syft_binary()?, &grype, Vec::new())?;
    let admin = store.session_for("admin").await?;
    let stub = FeedStub::start(None)?;
    // 1.16.0 has a wheel, which wins over its sdist; 1.15.0 has only an sdist.
    let wheel_digest = stub.publish_pypi("six", wheel("six", "1.16.0")?);
    stub.publish_pypi("six", sdist("six", "1.16.0")?);
    let sdist_digest = stub.publish_pypi("six", sdist("six", "1.15.0")?);
    stub.publish_pypi("requests", wheel("requests", "2.32.3")?);
    let body = feed("pypi", &stub.pypi_url(), &["six"], Value::Null);
    let id = server.create_connection(&admin, &body)?;
    assert_eq!(
        server.wait_for_status(&admin, &id, "ok")?["images_found"],
        2
    );
    let mut sql = store.sql().await?;
    for (version, digest) in [("1.16.0", &wheel_digest), ("1.15.0", &sdist_digest)] {
        let artifact_id = artifact_appears(&mut sql, digest).await?;
        let found = artifact(&mut sql, &artifact_id).await?;
        assert_eq!(found, format!("package pypi six {version}"));
        sbomd_and_scanned(&mut sql, &server, &artifact_id).await?;
        let (caveats, purls, entry) = sbom_of(&mut sql, &artifact_id).await?;
        assert_eq!(caveats, ["no_lock_file"]);
        assert_eq!(entry, json!(["no_lock_file"]));
        assert_eq!(purls, [format!("pkg:pypi/six@{version}")], "{version}");
    }
    let feed_paths: Vec<String> = stub
        .requests()
        .into_iter()
        .filter(|logged| logged.origin == "feed")
        .map(|logged| logged.target)
        .collect();
    assert!(
        feed_paths.iter().all(|path| path == "/simple/six/"),
        "{feed_paths:?}"
    );
    Ok(())
}
