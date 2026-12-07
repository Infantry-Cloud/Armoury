//! Story 2.7 end-to-end findings test (`test-db` step, served binary, both feed stubs, the pinned
//! Syft and Grype, and the pruned Grype DB in `fixtures/grype-db/`): a known-vulnerable version in
//! each of the five package ecosystems gets its expected finding.

mod blackbox;

use std::path::{Path, PathBuf};

use blackbox::{
    TestResult,
    database::Store,
    feed_archives::{crate_file, go_zip, jar, wheel},
    feed_stub::FeedStub,
    feeds::{feed, sbomd_and_scanned, served_with},
    file_feed::{FileFeed, MavenFile},
    onboarding::artifact_appears,
    sbom::{real_binary, syft_binary},
    scan::{DB_SOURCE, DB_VERSION},
    secret,
};
use serde_json::Value;
use sqlx::{PgPool, query, query_scalar};

/// The pruned DB (GitHub and NVD records of the five CVEs below), gzip'd, and its import record.
const DB: &[u8] = include_bytes!("fixtures/grype-db/6/vulnerability.db.gz");
const IMPORT: &str = include_str!("fixtures/grype-db/6/import.json");

/// A feeds folder with the pruned DB activated as `<feeds>/grype/<DB_VERSION>/6/`.
struct FeedsDir(PathBuf);

impl FeedsDir {
    fn create() -> TestResult<Self> {
        let root = std::env::temp_dir().join(format!("armoury-findings-feeds-{}", secret()));
        let folder = root.join("grype").join(DB_VERSION).join("6");
        std::fs::create_dir_all(&folder)?;
        let mut database = std::fs::File::create(folder.join("vulnerability.db"))?;
        std::io::copy(&mut flate2::read::GzDecoder::new(DB), &mut database)?;
        std::fs::write(folder.join("import.json"), IMPORT)?;
        Ok(Self(root))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for FeedsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[sqlx::test(migrations = false)]
async fn each_ecosystem_finds_its_known_vulnerability(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "feedfindings").await?;
    let feeds = FeedsDir::create()?;
    let mut sql = store.sql().await?;
    // The scan's DB row (its FK), as the feeds capability records a fetched DB.
    query(
        "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
         VALUES ($1, 'v6.1.10', '2026-12-05T06:20:24Z', $2, now())",
    )
    .bind(DB_VERSION)
    .bind(DB_SOURCE)
    .execute(&mut sql)
    .await?;
    let env = vec![(
        "ARMOURY_FEEDS_DIR",
        Some(feeds.path().display().to_string()),
    )];
    let server = served_with(&mut store, &syft_binary()?, &real_binary("grype")?, env)?;
    let admin = store.session_for("admin").await?;

    let packages = FeedStub::start(None)?;
    let files = FileFeed::start(None)?;
    let lodash = packages.publish_npm("lodash", "4.17.20")?;
    let requests = packages.publish_pypi("requests", wheel("requests", "2.31.0")?);
    let log4j = jar("org.apache.logging.log4j", "log4j-core", "2.14.1")?;
    let log4j = files.publish_maven(
        "org.apache.logging.log4j",
        "log4j-core",
        "2.14.1",
        MavenFile::Jar(log4j),
    );
    let locked = crate_file("app", "1.0.0", Some(&[("time", "0.1.43")]))?;
    let time = files.publish_cargo("app", "1.0.0", locked);
    let module = go_zip(
        "example.com/app",
        "v1.0.0",
        &[("golang.org/x/text", "v0.3.5")],
    )?;
    let text = files.publish_go("example.com/app", "v1.0.0", module);

    let cases = [
        (
            "npm",
            packages.npm_url(),
            "lodash",
            lodash,
            "CVE-2021-23337",
        ),
        (
            "pypi",
            packages.pypi_url(),
            "requests",
            requests,
            "CVE-2024-35195",
        ),
        (
            "maven",
            files.maven_url(),
            "org.apache.logging.log4j:log4j-core",
            log4j,
            "CVE-2021-44228",
        ),
        ("cargo", files.cargo_url(), "app", time, "CVE-2020-26235"),
        (
            "go",
            files.go_url(),
            "example.com/app",
            text,
            "CVE-2021-38561",
        ),
    ];
    for (kind, url, entry, _, _) in &cases {
        let id = server.create_connection(&admin, &feed(kind, url, &[entry], Value::Null))?;
        server.wait_for_status(&admin, &id, "ok")?;
    }
    for (kind, _, _, digest, cve) in &cases {
        let artifact = artifact_appears(&mut sql, digest).await?;
        sbomd_and_scanned(&mut sql, &server, &artifact).await?;
        let found: Vec<String> = query_scalar(
            "SELECT vulnerability_id FROM scan.findings WHERE artifact_id = $1::uuid ORDER BY 1",
        )
        .bind(&artifact)
        .fetch_all(&mut sql)
        .await?;
        assert!(
            found.iter().any(|id| id == cve),
            "{kind}: {cve} not in {found:?}\n{}",
            server.log()
        );
    }
    Ok(())
}
