//! Story 2.6 and 2.7 helpers: feed connection bodies, a served control plane with a given Syft and
//! Grype, and waiting for an artifact's SBOM and scan.

use std::path::Path;

use serde_json::{Value, json};
use sqlx::{PgConnection, query_scalar};

use super::{
    Server, TestResult,
    database::Store,
    sbom::sbom_becomes,
    scan::{FakeGrype, scan_becomes},
};

/// A feed connection body: repository-list mode, `entries` as its package filter.
pub fn feed(kind: &str, url: &str, entries: &[&str], credentials: Value) -> Value {
    let auth_type = if credentials.is_null() {
        "anonymous"
    } else {
        "basic"
    };
    let mut body = json!({ "kind": kind, "url": url, "auth_type": auth_type,
        "discovery_mode": "repository_list", "repositories": entries });
    if !credentials.is_null() {
        body["credentials"] = credentials;
    }
    body
}

/// A control plane whose Syft is `syft` and whose Grype is `grype`, with `env` on top.
pub fn served(
    store: &mut Store,
    syft: &Path,
    grype: &FakeGrype,
    env: Vec<(&'static str, Option<String>)>,
) -> TestResult<Server> {
    store.settings.serve_env.extend(grype.env());
    served_with(store, syft, &grype.program(), env)
}

/// A control plane whose Syft and Grype are these programs, with `env` on top.
pub fn served_with(
    store: &mut Store,
    syft: &Path,
    grype: &Path,
    env: Vec<(&'static str, Option<String>)>,
) -> TestResult<Server> {
    store.settings.serve_env.extend([
        ("ARMOURY_TEST_SYFT", Some(syft.display().to_string())),
        ("ARMOURY_TEST_GRYPE", Some(grype.display().to_string())),
    ]);
    store.settings.serve_env.extend(env);
    store.settings.serve()
}

/// Waits for the artifact's SBOM and scan to be `done`.
pub async fn sbomd_and_scanned(sql: &mut PgConnection, server: &Server, id: &str) -> TestResult {
    assert!(
        sbom_becomes(sql, id, "done").await?,
        "no SBOM:\n{}",
        server.log()
    );
    assert!(
        scan_becomes(sql, id, "done").await?,
        "no scan:\n{}",
        server.log()
    );
    Ok(())
}

/// The artifact's type, ecosystem, package name and version, space-separated.
pub async fn artifact(sql: &mut PgConnection, id: &str) -> TestResult<String> {
    Ok(query_scalar(
        "SELECT concat_ws(' ', artifact_type, ecosystem, repository, version) \
         FROM inventory.artifacts WHERE id = $1::uuid",
    )
    .bind(id)
    .fetch_one(sql)
    .await?)
}

/// The SBOM's caveats, its purls and the caveats of its `sbom.generated` entry.
pub async fn sbom_of(
    sql: &mut PgConnection,
    id: &str,
) -> TestResult<(Vec<String>, Vec<String>, Value)> {
    let caveats: Vec<String> =
        query_scalar("SELECT caveats FROM inventory.sboms WHERE artifact_id = $1::uuid")
            .bind(id)
            .fetch_one(&mut *sql)
            .await?;
    let purls: Vec<String> = query_scalar(
        "SELECT coalesce(purl, '') FROM inventory.sbom_packages WHERE artifact_id = $1::uuid ORDER BY 1",
    )
    .bind(id)
    .fetch_all(&mut *sql)
    .await?;
    let entry: Value = query_scalar(
        "SELECT payload->'caveats' FROM evidence.ledger WHERE entry_type = 'sbom.generated' \
         AND subject = 'artifact:' || $1",
    )
    .bind(id)
    .fetch_one(sql)
    .await?;
    Ok((caveats, purls, entry))
}
