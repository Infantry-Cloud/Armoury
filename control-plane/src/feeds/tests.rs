//! Unit tests of the feeds folder: the current DB, staging clean-up and the version rule.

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
fn the_version_is_the_schema_and_the_build_time() {
    let status = |valid, built: &str| Status {
        schema_version: "v6.1.10".to_owned(),
        from: "https://grype.anchore.io/databases/v6/db.tar.zst".to_owned(),
        built: built.to_owned(),
        valid,
    };
    assert_eq!(
        version(&status(true, "2026-12-05T06:20:24Z")).unwrap(),
        "v6.1.10_2026-12-05T06:20:24Z"
    );
    assert!(version(&status(false, "2026-12-05T06:20:24Z")).is_err());
    assert!(version(&status(true, "")).is_err());
    assert!(built("v6.1_2026-12-05T06:20:24Z").is_none());
    assert!(built("../etc_2026-12-05T06:20:24Z").is_none());
}
