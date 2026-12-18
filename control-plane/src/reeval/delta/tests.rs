//! Unit tests of the diff reading: Grype 0.122.1's `db diff -o json` shape, a trimmed real diff too.

use serde_json::json;

use super::*;

/// The real schema of Grype 0.122.1's diff.
const SCHEMA: &str = "anchore.io/schema/grype/db-diff/json/0.6.0/results";
/// The dev DBs of 10 and 11 Dec 2026, one package per ecosystem and two IDs per list.
const REAL: &str = include_str!("../../../tests/fixtures/grype-db-diff.json");

#[test]
fn the_diff_gives_package_keys_and_record_ids() {
    let document = json!({
        "schema": SCHEMA,
        "databases": {
            "before": { "buildTimestamp": "2026-12-10 06:20:24 +0000 UTC", "modelVersion": "v6.1.10", "revision": 1 },
            "after": { "buildTimestamp": "2026-12-11 06:20:24 +0000 UTC", "modelVersion": "v6.1.10", "revision": 1 }
        },
        "packages": [
            { "ecosystem": "deb", "name": "openssl",
              "vulnerabilities": { "added": [{ "provider": "debian", "id": "CVE-2026-0001" }] } },
            { "ecosystem": "java-archive", "name": "org.apache.logging.log4j:log4j-core",
              "vulnerabilities": { "removed": [{ "provider": "github", "id": "GHSA-jfh8-c2jp-5v3q" }] } },
            { "ecosystem": "npm", "name": "@babel/core",
              "vulnerabilities": { "modified": [{ "provider": "github", "id": "GHSA-aaaa-bbbb-cccc" }] } },
            { "ecosystem": "cpe", "name": "Node.js", "cpe": "cpe:2.3:a:nodejs:node\\.js:*:*:*:*:*:*:*:*",
              "vulnerabilities": { "added": [{ "provider": "nvd", "id": "CVE-2026-0002" }] } }
        ],
        "vulnerabilities": {
            "added": [{ "provider": "nvd", "id": "CVE-2026-0002" }],
            "modified": [{ "provider": "nvd", "id": "CVE-2025-9999" }],
            "removed": [{ "provider": "alpine", "id": "CVE-2024-1111" }]
        }
    });
    let delta = parse(document.to_string().as_bytes()).unwrap();
    assert_eq!(
        delta.keys,
        [
            "@babel/core",
            "node-js",
            "openssl",
            "org-apache-logging-log4j:log4j-core"
        ]
    );
    assert_eq!(
        delta.ids,
        [
            "CVE-2024-1111",
            "CVE-2025-9999",
            "CVE-2026-0001",
            "CVE-2026-0002",
            "GHSA-aaaa-bbbb-cccc",
            "GHSA-jfh8-c2jp-5v3q"
        ]
    );
}

#[test]
fn a_real_diff_gives_every_ecosystem_its_keys() {
    let delta = parse(REAL.as_bytes()).unwrap();
    assert_eq!(
        delta.keys,
        [
            "365-apps",
            "389-ds-base",
            "7zip",
            "@highflame/overwatch-linux-x64",
            "airflow",
            "azio-perti",
            "d7y-io/dragonfly/v2",
            "de-tk-opensource:secon-tool",
            "microsoft-aspnetcore-app",
            "net-imap",
            "prometheus",
            "riari/laravel-forum"
        ]
    );
    for id in [
        "CVE-2026-147351",
        "GHSA-2c7x-4vwq-c58v",
        "ALSA-2026:110541",
        "CVE-2026-0342",
    ] {
        assert!(delta.ids.contains(&id.to_owned()), "{id}: {:?}", delta.ids);
    }
    assert_eq!(delta.ids.len(), 24, "the unique IDs of the fixture");
}

/// The pruned DB fixture, gzipped, and its import record.
const DB: &[u8] = include_bytes!("../../../tests/fixtures/grype-db/6/vulnerability.db.gz");
const IMPORT: &str = include_str!("../../../tests/fixtures/grype-db/6/import.json");

/// A DB version folder `<root>/<version>/6/` made from the fixture.
fn version_folder(root: &Path, version: &str) -> Database {
    let folder = root.join(version);
    let schema = folder.join(SCHEMA_FOLDER);
    std::fs::create_dir_all(&schema).unwrap();
    let mut db = std::fs::File::create(schema.join("vulnerability.db")).unwrap();
    std::io::copy(&mut flate2::read::GzDecoder::new(DB), &mut db).unwrap();
    std::fs::write(schema.join("import.json"), IMPORT).unwrap();
    Database {
        version: version.to_owned(),
        folder,
    }
}

/// `grype db status` of a version folder, as each scan's DB check runs it.
async fn status(grype: &Path, db: &Database, home: &Path) -> Result<Vec<u8>, tools::Error> {
    let mut env = feeds::db_env(&db.folder, home);
    env.push(("GRYPE_DB_AUTO_UPDATE".to_owned(), "false".to_owned()));
    let args = ["db", "status", "-o", "json"].map(str::to_owned).to_vec();
    let output = tools::run(tools::Invocation {
        program: grype,
        args,
        env,
        timeout: Duration::from_secs(60),
        workdir: home,
    })
    .await?;
    Ok(output.stdout)
}

#[tokio::test]
async fn the_real_diff_leaves_the_current_database_valid() {
    let grype = tools::locate("grype", std::env::var_os("PATH"));
    assert!(grype.is_file(), "no grype on PATH; run `mise install`");
    let root = std::env::temp_dir().join(format!("armoury-diff-{}", uuid::Uuid::now_v7()));
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let previous = version_folder(&root, "previous");
    let current = version_folder(&root, "current");

    let output = diff(&grype, &previous, &current).await.unwrap();
    parse(&output).unwrap();
    // Only the current DB is scanned again; the previous one may carry the diff's statistics.
    let answer = status(&grype, &current, &home).await;
    let valid = answer
        .as_ref()
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
        .is_some_and(|status| status["valid"] == json!(true));
    assert!(valid, "{answer:?}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_empty_diff_selects_nothing_and_other_output_is_refused() {
    let empty = json!({ "schema": SCHEMA, "databases": {} }).to_string();
    assert_eq!(parse(empty.as_bytes()).unwrap(), Delta::default());
    assert!(parse(b"not json").is_err());
    assert!(
        parse(br#"{"matches": []}"#).is_err(),
        "a document without a schema"
    );
    // Another schema could move the fields that select work: refused, never read as empty.
    let other = json!({ "schema": "anchore.io/schema/grype/db-diff/json/1.0.0/results" });
    assert!(parse(other.to_string().as_bytes()).is_err());
    let nameless = json!({ "schema": SCHEMA, "packages": [{ "ecosystem": "npm" }] });
    assert!(parse(nameless.to_string().as_bytes()).is_err());
}
