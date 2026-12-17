//! Story 4.2 helpers: a served fleet of three artifacts (A from source `openssl`, B, C) with their
//! scans done on `DB_VERSION`, the DB versions and delta the tests publish, and run and scan reads.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{PgConnection, query_as, query_scalar};

use super::{
    Server, TestResult,
    connections::body,
    database::Store,
    registry_image::Image,
    registry_stub::RegistryStub,
    sbom::FakeSyft,
    scan::{CLEAN_MARKER, FakeGrype, completed_becomes},
};

pub const V2: (&str, &str) = ("v6.1.10", "2026-12-06T06:20:24Z");
pub const V3: (&str, &str) = ("v6.1.10", "2026-12-07T06:20:24Z");
/// Two 30 s ticks (start, finish), the update and the scans.
pub const RUNS_WITHIN: Duration = Duration::from_secs(180);
/// A delta that names A's source package (`openssl`) and an alias of B's findings.
pub const DIFF: &str = r#"{"schema": "anchore.io/schema/grype/db-diff/json/0.6.0/results", "databases": {},
  "packages": [{"ecosystem": "deb", "name": "openssl",
    "vulnerabilities": {"added": [{"provider": "debian", "id": "CVE-2026-0001"}]}}],
  "vulnerabilities": {"modified": [{"provider": "github", "id": "GHSA-hrxh-6v49-42gf"}]}}"#;

pub fn version((schema, built): (&str, &str)) -> String {
    format!("{schema}_{built}")
}

/// The fleet: A (`libssl3` from source `openssl`), B and C (`musl`), each with its SBOM and its
/// scan done on `DB_VERSION`; `findings` says which of them get the fixture's matches.
pub struct Fleet {
    pub server: Server,
    pub registry: RegistryStub,
    pub syft: FakeSyft,
    pub ids: [String; 3],
}

pub fn sbom(package: (&str, &str), findings: bool) -> String {
    let source = if findings { "app" } else { CLEAN_MARKER };
    json!({ "descriptor": { "name": "syft", "version": "1.57.2" }, "source": { "name": source },
        "artifacts": [{ "id": "p1", "name": package.0, "version": "1", "type": "deb", "purl": package.1 }] })
    .to_string()
}

pub async fn fleet(store: &mut Store, grype: &FakeGrype, findings: [bool; 3]) -> TestResult<Fleet> {
    let syft = fleet_syft(store, grype, findings)?;
    let server = store.settings.serve()?;
    enumerated(store, server, syft).await
}

/// The fleet's Syft, with it, `grype` and a 1 s DB update interval in the `serve` settings.
pub fn fleet_syft(
    store: &mut Store,
    grype: &FakeGrype,
    findings: [bool; 3],
) -> TestResult<FakeSyft> {
    let packages = [
        ("libssl3", "pkg:deb/debian/libssl3@3.0.11?upstream=openssl"),
        ("busybox", "pkg:apk/alpine/busybox@1.36.1"),
        ("musl", "pkg:apk/alpine/musl@1.2.5"),
    ];
    let sboms: Vec<String> = packages
        .iter()
        .zip(findings)
        .map(|(package, findings)| sbom(*package, findings))
        .collect();
    let syft = FakeSyft::new(&format!(
        "case \"$*\" in *team/a@*) echo '{}' ;; *team/b@*) echo '{}' ;; *) echo '{}' ;; esac",
        sboms[0], sboms[1], sboms[2]
    ))?;
    let env = &mut store.settings.serve_env;
    env.push(("ARMOURY_TEST_SYFT", Some(syft.path.display().to_string())));
    env.push(("ARMOURY_FEEDS_UPDATE_INTERVAL", Some("1s".to_owned())));
    env.extend(grype.env());
    Ok(syft)
}

/// The fleet on `server`, a control plane that has a DB: A, B and C enumerated and scanned.
pub async fn enumerated(store: &Store, server: Server, syft: FakeSyft) -> TestResult<Fleet> {
    let admin = store.session_for("admin").await?;
    let registry = RegistryStub::anonymous()?;
    for name in ["a", "b", "c"] {
        registry.image(&format!("team/{name}"), "1", &Image::alpine(name));
    }
    let saved = body(&registry.url(), "anonymous", "catalog", &[], Value::Null);
    let connection = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &connection, "ok")?;
    let mut sql = store.sql().await?;
    assert!(completed_becomes(&mut sql, 3).await?, "{}", server.log());
    let mut ids = Vec::new();
    for name in ["a", "b", "c"] {
        let id: String =
            query_scalar("SELECT id::text FROM inventory.artifacts WHERE repository = $1")
                .bind(format!("team/{name}"))
                .fetch_one(&mut sql)
                .await?;
        ids.push(id);
    }
    let ids = ids.try_into().map_err(|_| "three artifacts")?;
    Ok(Fleet {
        server,
        registry,
        syft,
        ids,
    })
}

/// Polls until the run of `version` has `outcome` (`waiting` for none yet).
pub async fn run_becomes(sql: &mut PgConnection, version: &str, outcome: &str) -> TestResult<bool> {
    run_becomes_within(sql, version, outcome, RUNS_WITHIN).await
}

/// `run_becomes`, polling for `within`.
pub async fn run_becomes_within(
    sql: &mut PgConnection,
    version: &str,
    outcome: &str,
    within: Duration,
) -> TestResult<bool> {
    let started = std::time::Instant::now();
    while started.elapsed() < within {
        let found: Option<Option<String>> =
            query_scalar("SELECT outcome FROM reeval.runs WHERE version = $1")
                .bind(version)
                .fetch_optional(&mut *sql)
                .await?;
        if found.is_some_and(|found| found.as_deref().unwrap_or("waiting") == outcome) {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(false)
}

pub async fn selected(sql: &mut PgConnection, version: &str) -> TestResult<Vec<String>> {
    Ok(
        query_scalar("SELECT artifact_id::text FROM reeval.selected WHERE version = $1 ORDER BY 1")
            .bind(version)
            .fetch_all(sql)
            .await?,
    )
}

pub async fn scan_db(sql: &mut PgConnection, id: &str) -> TestResult<String> {
    Ok(
        query_scalar("SELECT db_version FROM scan.scans WHERE artifact_id = $1::uuid")
            .bind(id)
            .fetch_one(sql)
            .await?,
    )
}

/// One artifact's findings: (key ID, package ID), sorted.
pub async fn findings(sql: &mut PgConnection, id: &str) -> TestResult<Vec<(String, String)>> {
    Ok(query_as(
        "SELECT vulnerability_id, package_id FROM scan.findings WHERE artifact_id = $1::uuid ORDER BY 1, 2",
    )
    .bind(id)
    .fetch_all(sql)
    .await?)
}

/// The history versions of one artifact's scan and findings.
pub async fn history(sql: &mut PgConnection, id: &str) -> TestResult<(i64, i64)> {
    Ok(query_as(
        "SELECT (SELECT count(*) FROM scan.scans_history WHERE artifact_id = $1::uuid), \
         (SELECT count(*) FROM scan.findings_history WHERE artifact_id = $1::uuid)",
    )
    .bind(id)
    .fetch_one(sql)
    .await?)
}

pub fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}
