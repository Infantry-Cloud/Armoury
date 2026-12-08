//! Story 2.7 end-to-end findings test (`test-db` step, served binary, both feed stubs, the pinned
//! Syft and Grype, and the pruned Grype DB in `fixtures/grype-db/`): a known-vulnerable version in
//! each of the five package ecosystems gets its expected finding, also when the feed publishes the
//! vulnerable crate or Go module itself (DW-100): Armoury puts that package into its SBOM.

use std::path::{Path, PathBuf};

use crate::blackbox::{
    TestResult,
    database::Store,
    feed_archives::{crate_file, go_zip, jar, wheel},
    feed_stub::FeedStub,
    feeds::{feed, sbomd_and_scanned, served_with},
    file_feed::{FileFeed, MavenFile},
    logged_line,
    onboarding::artifact_appears,
    registry_image::sha256,
    sbom::{real_binary, syft_binary},
    scan::{DB_SOURCE, DB_VERSION},
    secret,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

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

/// A vulnerability ID and the purl of the package it is found on.
type Finding = (&'static str, &'static str);
const LODASH: Finding = ("CVE-2021-23337", "pkg:npm/lodash@4.17.20");
const REQUESTS: Finding = ("CVE-2024-35195", "pkg:pypi/requests@2.31.0");
const LOG4J: Finding = (
    "CVE-2021-44228",
    "pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1",
);
const TIME: Finding = ("CVE-2020-26235", "pkg:cargo/time@0.1.43");
const TEXT: Finding = ("CVE-2021-38561", "pkg:golang/golang.org/x/text@v0.3.5");

/// A feed version: its filter entry and digest, the finding it must get, and the published
/// package that Armoury (not Syft) put into its SBOM with how the log says it did (`supplied`).
struct Case {
    kind: &'static str,
    url: String,
    entry: &'static str,
    digest: String,
    finding: Finding,
    supplied: Option<(&'static str, &'static str)>,
}

/// The entries of the artifact's stored SBOM; its digest, key, package count, package index and
/// `sbom.generated` entry must all be of the stored bytes.
async fn stored_entries(
    sql: &mut PgConnection,
    store: &Store,
    artifact: &str,
) -> TestResult<Vec<Value>> {
    let (key, digest, count): (String, String, i32) = query_as(
        "SELECT object_key, sbom_digest, package_count FROM inventory.sboms \
         WHERE artifact_id = $1::uuid",
    )
    .bind(artifact)
    .fetch_one(&mut *sql)
    .await?;
    let objects = store.object_store.objects();
    let (_, bytes) = objects
        .iter()
        .find(|(stored, _)| *stored == key)
        .ok_or_else(|| format!("no object {key}"))?;
    assert_eq!(digest, sha256(bytes), "the digest of the stored bytes");
    assert_eq!(key, digest.replacen(':', "/", 1));
    let (entry_digest, entry_count): (Option<String>, i32) = query_as(
        "SELECT payload_digest, (payload->>'package_count')::int FROM evidence.ledger \
         WHERE entry_type = 'sbom.generated' AND subject = 'artifact:' || $1",
    )
    .bind(artifact)
    .fetch_one(&mut *sql)
    .await?;
    assert_eq!(entry_digest.as_deref(), Some(digest.as_str()));
    let indexed: i64 =
        query_scalar("SELECT count(*) FROM inventory.sbom_packages WHERE artifact_id = $1::uuid")
            .bind(artifact)
            .fetch_one(sql)
            .await?;
    let document: Value = serde_json::from_slice(bytes)?;
    let entries = document["artifacts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(i64::from(count), indexed);
    assert_eq!(entry_count, count);
    assert_eq!(entries.len(), usize::try_from(count)?, "{entries:?}");
    Ok(entries)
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

    // The feed publishes the vulnerable crate (as most crates, without Cargo.lock) and module themselves.
    let own_crate = files.publish_cargo("time", "0.1.43", crate_file("time", "0.1.43", None)?);
    let own_module = go_zip("golang.org/x/text", "v0.3.5", &[])?;
    let own_module = files.publish_go("golang.org/x/text", "v0.3.5", own_module);

    let case = |kind, url: &str, entry, digest, finding, supplied| Case {
        kind,
        url: url.to_owned(),
        entry,
        digest,
        finding,
        supplied,
    };
    let (npm, pypi, maven) = (packages.npm_url(), packages.pypi_url(), files.maven_url());
    let (cargo, go) = (files.cargo_url(), files.go_url());
    let log4j_name = "org.apache.logging.log4j:log4j-core";
    let app = Some(("pkg:cargo/app@1.0.0", "completed"));
    let module = Some(("pkg:golang/example.com/app@v1.0.0", "added"));
    let cases = [
        case("npm", &npm, "lodash", lodash, LODASH, None),
        case("pypi", &pypi, "requests", requests, REQUESTS, None),
        case("maven", &maven, log4j_name, log4j, LOG4J, None),
        case(
            "cargo",
            &cargo,
            "time",
            own_crate,
            TIME,
            Some((TIME.1, "added")),
        ),
        case(
            "go",
            &go,
            "golang.org/x/text",
            own_module,
            TEXT,
            Some((TEXT.1, "added")),
        ),
        case("cargo", &cargo, "app", time, TIME, app),
        case("go", &go, "example.com/app", text, TEXT, module),
    ];
    for case in &cases {
        let body = feed(case.kind, &case.url, &[case.entry], Value::Null);
        let id = server.create_connection(&admin, &body)?;
        server.wait_for_status(&admin, &id, "ok")?;
    }
    for case in &cases {
        let what = format!("{} {}", case.kind, case.entry);
        let artifact = artifact_appears(&mut sql, &case.digest).await?;
        sbomd_and_scanned(&mut sql, &server, &artifact).await?;
        let found: Vec<(String, Option<String>)> = query_as(
            "SELECT vulnerability_id, purl FROM scan.findings WHERE artifact_id = $1::uuid ORDER BY 1",
        )
        .bind(&artifact)
        .fetch_all(&mut sql)
        .await?;
        let (cve, vulnerable) = case.finding;
        let expected = (cve.to_owned(), Some(vulnerable.to_owned()));
        assert!(
            found.contains(&expected),
            "{what}: {expected:?} not in {found:?}\n{}",
            server.log()
        );
        // Only the published crate or module is Armoury's entry, once, and the log says how.
        let entries = stored_entries(&mut sql, &store, &artifact).await?;
        let by_armoury: Vec<&Value> = entries
            .iter()
            .filter(|entry| entry["foundBy"] == "armoury-published-package")
            .map(|entry| &entry["purl"])
            .collect();
        let supplied: Vec<&str> = case.supplied.iter().map(|(purl, _)| *purl).collect();
        assert_eq!(by_armoury, supplied, "{what}: {entries:?}");
        for purl in supplied {
            let listed = entries.iter().filter(|entry| entry["purl"] == purl);
            assert_eq!(listed.count(), 1, "{what}: {entries:?}");
        }
        let how = case.supplied.map_or("none", |(_, how)| how);
        let field = format!("\"published_package\":\"{how}\"");
        assert!(
            logged_line(&server, &["SBOM generated", &artifact, &field])?,
            "{what}: {how}\n{}",
            server.log()
        );
    }
    Ok(())
}
