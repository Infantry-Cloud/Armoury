//! Unit tests of the feeds folder: the current DB, staging clean-up, the listing and status checks
//! and the retention.

use super::*;

fn feeds_in(dir: &Path, air_gapped: bool) -> Feeds {
    let pool = PgPool::connect_lazy("postgres://localhost/none").unwrap();
    Feeds::open(dir, PathBuf::from("grype"), air_gapped, pool).unwrap()
}

fn temp() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("armoury-feeds-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn the_current_db_is_the_latest_built() {
    let dir = temp();
    let feeds = feeds_in(&dir, false);
    assert_eq!(feeds.current().unwrap(), None);
    let root = dir.join("grype");
    for name in [
        "v6.1.10_2026-12-05T06:20:24Z",
        "v6.1.9_2026-12-06T06:20:24Z",
        "v6.1.10_2026-12-04T06:20:24Z",
        // Neither a version folder nor a folder: never current.
        "v6.1.10_2026-12-07T06:20:24",
        "notes",
    ] {
        std::fs::create_dir(root.join(name)).unwrap();
    }
    std::fs::write(root.join("v6.1.10_2026-12-08T06:20:24Z"), b"file").unwrap();
    assert_eq!(
        feeds.current().unwrap(),
        Some(Database {
            version: "v6.1.9_2026-12-06T06:20:24Z".to_owned(),
            folder: root.join("v6.1.9_2026-12-06T06:20:24Z"),
        })
    );
    assert_eq!(
        feeds.latest_two().unwrap().1.map(|db| db.version),
        Some("v6.1.10_2026-12-05T06:20:24Z".to_owned()),
        "the previous DB is the next latest built"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn staging_folders_are_removed_at_open() {
    let dir = temp();
    let root = dir.join("grype");
    let staging = root.join(format!("{STAGING}left"));
    std::fs::create_dir_all(staging.join("db/6")).unwrap();
    std::fs::create_dir_all(root.join("v6.1.10_2026-12-05T06:20:24Z")).unwrap();
    let feeds = feeds_in(&dir, true);
    assert!(!staging.exists(), "a killed fetch's staging folder is gone");
    assert!(feeds.current().unwrap().is_some(), "an activated DB stays");
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn a_missing_db_reads_by_mode() {
    let dir = temp();
    assert_eq!(
        feeds_in(&dir, true).missing_reason(),
        "no vulnerability database — import a feed bundle"
    );
    assert_eq!(
        feeds_in(&dir, false).missing_reason(),
        "no vulnerability database yet — the download has not finished"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_version_folder_name_is_the_schema_and_the_build_time() {
    assert!(built("v6.1.10_2026-12-05T06:20:24Z").is_some());
    assert!(built("v6.1_2026-12-05T06:20:24Z").is_none());
    assert!(built("../etc_2026-12-05T06:20:24Z").is_none());
}

const CHECKSUM: &str = "sha256:78c1b988c512d760d6145213c05c28da0d95dca1c90db157dba3991354b56ea8";

fn listing(changes: serde_json::Value) -> Result<listing::Candidate, Error> {
    let mut body = serde_json::json!({
        "status": "active",
        "schemaVersion": "v6.1.10",
        "built": "2026-12-05T06:20:24Z",
        "path": "vulnerability-db_v6.1.10_2026-12-05T00:21:50Z_1796451624.tar.zst",
        "checksum": CHECKSUM,
    });
    for (name, value) in changes.as_object().unwrap() {
        body[name] = value.clone();
    }
    let url = "https://grype.anchore.io/databases/v6/latest.json?x=1"
        .parse()
        .unwrap();
    listing::candidate(serde_json::from_value(body).unwrap(), &url)
}

#[test]
fn a_listing_is_checked_before_any_download() {
    let candidate = listing(serde_json::json!({})).unwrap();
    assert_eq!(candidate.version, "v6.1.10_2026-12-05T06:20:24Z");
    assert_eq!(
        candidate.archive.as_str(),
        "https://grype.anchore.io/databases/v6/vulnerability-db_v6.1.10_2026-12-05T00:21:50Z_1796451624.tar.zst",
        "the archive is beside the listing"
    );
    assert_eq!(candidate.checksum, CHECKSUM);
    for (changes, reason) in [
        (serde_json::json!({ "status": "deprecated" }), "status"),
        (
            serde_json::json!({ "schemaVersion": "v7.0.0" }),
            "schema version",
        ),
        (
            serde_json::json!({ "schemaVersion": "v6.1" }),
            "schema version",
        ),
        (
            serde_json::json!({ "built": "2026-12-05 06:20:24Z" }),
            "build time",
        ),
        (serde_json::json!({ "built": "yesterday" }), "build time"),
        (
            serde_json::json!({ "built": "2026-12-05T06:20:24" }),
            "build time",
        ),
        (serde_json::json!({ "checksum": "sha256:78C1" }), "checksum"),
        (
            serde_json::json!({ "checksum": format!("sha512:{}", &CHECKSUM[7..]) }),
            "checksum",
        ),
        (serde_json::json!({ "path": "../db.tar.zst" }), "path"),
        (serde_json::json!({ "path": "a%2Fb.tar.zst" }), "path"),
        (serde_json::json!({ "path": "" }), "path"),
    ] {
        let error = listing(changes.clone()).unwrap_err().to_string();
        assert!(error.contains(reason), "{changes}: {error}");
    }
}

#[test]
fn the_imported_db_must_be_the_listed_one() {
    let candidate = listing(serde_json::json!({})).unwrap();
    let status = |schema: &str, built: &str, valid: bool| -> update::Status {
        serde_json::from_value(serde_json::json!({
            "schemaVersion": schema, "built": built, "valid": valid, "from": "manual import",
        }))
        .unwrap()
    };
    let check = |status| update::check_status(&status, &candidate);
    assert!(check(status("v6.1.10", "2026-12-05T06:20:24Z", true)).is_ok());
    assert!(check(status("v6.1.10", "2026-12-05T06:20:24Z", false)).is_err());
    assert!(check(status("v6.1.11", "2026-12-05T06:20:24Z", true)).is_err());
    assert!(check(status("v6.1.10", "2026-12-06T06:20:24Z", true)).is_err());
}

#[tokio::test]
async fn retention_keeps_the_current_and_previous_versions() {
    let dir = temp();
    let root = dir.join("grype");
    let (oldest, previous, current) = (
        "v6.1.10_2026-12-04T06:20:24Z",
        "v6.1.9_2026-12-05T06:20:24Z",
        "v6.1.10_2026-12-06T06:20:24Z",
    );
    for name in [previous, oldest, current, "notes"] {
        std::fs::create_dir_all(root.join(name).join("6")).unwrap();
    }
    let feeds = feeds_in(&dir, false);
    let mut left: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        ["notes", current, previous],
        "the oldest version is removed at open"
    );
    assert_eq!(feeds.current().unwrap().unwrap().version, current);
    std::fs::remove_dir_all(dir).unwrap();
}
