//! Story 2.6 and 2.7 onboarding tests (`test-db` step, served binary with a 10 s re-enumeration
//! interval, the feed stubs, fake Syft and Grype): a version published to an npm, PyPI, Maven,
//! Cargo or Go feed is found, SBOM'd and scanned without a trigger, one test per connector (FR9).

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    feed_archives::{crate_file, go_zip, jar, wheel},
    feed_stub::FeedStub,
    feeds::{feed, sbomd_and_scanned, served},
    file_feed::{FileFeed, MavenFile},
    onboarding::{artifact_appears, every_ten_seconds},
    scan::{FakeGrype, fake_syft},
};
use serde_json::Value;
use sqlx::{PgPool, query_scalar};

/// A feed of `kind` on `stub` at `url`, filtered by `entries`, where `publish` adds a version.
struct Feed<'a, S> {
    kind: &'a str,
    stub: S,
    url: String,
    entries: &'a [&'a str],
    publish: fn(&S, &str) -> TestResult<String>,
}

/// A feed with one version, then a second published after the first run: only re-enumeration
/// can find it, and it is SBOM'd and scanned with no trigger. `versions` are the two versions.
async fn a_published_version_is_found<S>(
    superuser: PgPool,
    label: &str,
    feed_of: Feed<'_, S>,
    versions: [&str; 2],
) -> TestResult {
    let Feed {
        kind,
        stub,
        url,
        entries,
        publish,
    } = feed_of;
    let mut store = Store::create(&superuser, label).await?;
    let (grype, syft) = (FakeGrype::new()?, fake_syft()?);
    let server = served(&mut store, &syft.path, &grype, every_ten_seconds())?;
    let admin = store.session_for("admin").await?;
    let first = publish(&stub, versions[0])?;
    let id = server.create_connection(&admin, &feed(kind, &url, entries, Value::Null))?;
    server.wait_for_status(&admin, &id, "ok")?;
    let mut sql = store.sql().await?;
    let first = artifact_appears(&mut sql, &first).await?;
    sbomd_and_scanned(&mut sql, &server, &first).await?;

    let published = publish(&stub, versions[1])?;
    let second = artifact_appears(&mut sql, &published).await?;
    sbomd_and_scanned(&mut sql, &server, &second).await?;
    let discovered: Value = query_scalar(
        "SELECT payload FROM evidence.ledger WHERE entry_type = 'artifact.discovered' \
         AND subject = 'artifact:' || $1",
    )
    .bind(&second)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(discovered["ecosystem"], kind);
    assert_eq!(discovered["version"], versions[1]);
    let runs: i64 = query_scalar(
        "SELECT count(*) FROM river.river_job WHERE kind = 'inventory.enumerate' \
         AND state = 'completed'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert!(runs >= 2, "a re-enumeration found it");
    Ok(())
}

const VERSIONS: [&str; 2] = ["1.0.0", "1.1.0"];

#[sqlx::test(migrations = false)]
async fn a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let stub = FeedStub::start(None)?;
    let feed = Feed {
        kind: "npm",
        url: stub.npm_url(),
        stub,
        entries: &["@team/"],
        publish: |stub, version| stub.publish_npm("@team/app", version),
    };
    a_published_version_is_found(superuser, "feednpmnew", feed, VERSIONS).await
}

#[sqlx::test(migrations = false)]
async fn a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let stub = FeedStub::start(None)?;
    let feed = Feed {
        kind: "pypi",
        url: stub.pypi_url(),
        stub,
        entries: &["six"],
        publish: |stub, version| Ok(stub.publish_pypi("six", wheel("six", version)?)),
    };
    a_published_version_is_found(superuser, "feedpypinew", feed, VERSIONS).await
}

#[sqlx::test(migrations = false)]
async fn a_published_maven_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let stub = FileFeed::start(None)?;
    let feed = Feed {
        kind: "maven",
        url: stub.maven_url(),
        stub,
        entries: &["org.example"],
        publish: |stub, version| {
            let file = MavenFile::Jar(jar("org.example", "app", version)?);
            Ok(stub.publish_maven("org.example", "app", version, file))
        },
    };
    a_published_version_is_found(superuser, "feedmavennew", feed, VERSIONS).await
}

#[sqlx::test(migrations = false)]
async fn a_published_cargo_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let stub = FileFeed::start(None)?;
    let feed = Feed {
        kind: "cargo",
        url: stub.cargo_url(),
        stub,
        entries: &["app"],
        publish: |stub, version| {
            Ok(stub.publish_cargo("app", version, crate_file("app", version, None)?))
        },
    };
    a_published_version_is_found(superuser, "feedcargonew", feed, VERSIONS).await
}

#[sqlx::test(migrations = false)]
async fn a_published_go_version_is_found_sbomd_and_scanned_without_a_trigger(
    superuser: PgPool,
) -> TestResult {
    let stub = FileFeed::start(None)?;
    let feed = Feed {
        kind: "go",
        url: stub.go_url(),
        stub,
        entries: &["example.com/app"],
        publish: |stub, version| {
            Ok(stub.publish_go(
                "example.com/app",
                version,
                go_zip("example.com/app", version, &[])?,
            ))
        },
    };
    a_published_version_is_found(superuser, "feedgonew", feed, ["v1.0.0", "v1.1.0"]).await
}
