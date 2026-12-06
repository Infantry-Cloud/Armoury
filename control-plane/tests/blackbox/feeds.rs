//! Story 2.6 helpers: feed connection bodies, a served control plane with a given Syft and Grype,
//! and waiting for an artifact's SBOM and scan.

use std::path::Path;

use serde_json::{Value, json};
use sqlx::PgConnection;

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
    store.settings.serve_env.extend([
        ("ARMOURY_TEST_SYFT", Some(syft.display().to_string())),
        (
            "ARMOURY_TEST_GRYPE",
            Some(grype.program().display().to_string()),
        ),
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
