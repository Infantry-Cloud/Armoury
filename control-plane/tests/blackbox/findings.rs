//! Story 2.10 helpers: a served store after its start tick, checked artifacts, finding rows written
//! by SQL, a recorded Grype DB and where an artifact is (its repository and tags).

use serde_json::Value;
use sqlx::{PgConnection, PgPool, query};

use super::{
    Server, TestResult,
    database::Store,
    onboarding::reenumerated_at_start,
    posture::{artifact, sbom, scan},
};

/// The 200 JSON answer of `GET path` for `session`.
pub fn get(server: &Server, path: &str, session: &str) -> TestResult<Value> {
    let response = server.with_session("GET", path, session)?;
    assert_eq!(response.status, 200, "{path}: {}", response.body);
    response.json()
}

/// A served store with a 20 min interval, after its start tick; with an auditor session.
pub async fn served(superuser: &PgPool, label: &str) -> TestResult<(Store, Server, String)> {
    let mut store = Store::create(superuser, label).await?;
    store
        .settings
        .serve_env
        .push(("ARMOURY_REENUMERATE_INTERVAL", Some("20m".to_owned())));
    let server = store.settings.serve()?;
    let mut sql = store.sql().await?;
    assert!(reenumerated_at_start(&mut sql).await?, "{}", server.log());
    let auditor = store.session_for("auditor").await?;
    Ok((store, server, auditor))
}

/// Present artifacts with a done SBOM and scan on `db`; `removed` ones are no longer present.
pub async fn checked(
    sql: &mut PgConnection,
    db: &str,
    artifacts: &[(u32, &str, bool)],
) -> TestResult {
    for &(n, connection, removed) in artifacts {
        artifact(sql, n, connection, None, removed).await?;
        sbom(sql, n, "done").await?;
        scan(sql, n, "done", db).await?;
    }
    Ok(())
}

/// One finding: a key ID in one package version, with the record's severity, description and fix.
#[derive(Clone, Copy, Debug)]
pub struct Finding<'a> {
    pub vulnerability_id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub package_type: &'a str,
    pub purl: Option<&'a str>,
    pub severity: &'a str,
    pub description: Option<&'a str>,
    pub fix_state: &'a str,
    pub fix_versions: &'a [&'a str],
}

impl<'a> Finding<'a> {
    /// `vulnerability_id` with `severity` in npm `lib` 1.0.0, no description and an unknown fix.
    pub fn new(vulnerability_id: &'a str, severity: &'a str) -> Self {
        Self {
            vulnerability_id,
            name: "lib",
            version: "1.0.0",
            package_type: "npm",
            purl: None,
            severity,
            description: None,
            fix_state: "unknown",
            fix_versions: &[],
        }
    }
}

/// The finding on artifact `n`; the package ID tells apart purls that differ only in qualifiers.
pub async fn finding(sql: &mut PgConnection, n: u32, finding: &Finding<'_>) -> TestResult {
    let package_id = format!(
        "{}@{} {}",
        finding.name,
        finding.version,
        finding.purl.unwrap_or_default()
    );
    query(
        "INSERT INTO scan.findings (artifact_id, package_id, vulnerability_id, aliases, severity, \
         severity_source, description, package_name, package_version, package_type, purl, \
         fix_state, fix_versions) \
         VALUES (('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid, $2, $3, ARRAY[$3], \
         $4, CASE WHEN $4 <> 'unrated' THEN $3 END, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(n.to_string())
    .bind(package_id)
    .bind(finding.vulnerability_id)
    .bind(finding.severity)
    .bind(finding.description)
    .bind(finding.name)
    .bind(finding.version)
    .bind(finding.package_type)
    .bind(finding.purl)
    .bind(finding.fix_state)
    .bind(finding.fix_versions)
    .execute(sql)
    .await?;
    Ok(())
}

/// `finding` on artifact `n` with `aliases` beside its key ID.
pub async fn aliased(
    sql: &mut PgConnection,
    n: u32,
    found: &Finding<'_>,
    aliases: &[&str],
) -> TestResult {
    finding(sql, n, found).await?;
    query(
        "UPDATE scan.findings SET aliases = (SELECT array_agg(DISTINCT alias ORDER BY alias) \
         FROM unnest(aliases || $3) AS alias) WHERE vulnerability_id = $2 \
         AND artifact_id = ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid",
    )
    .bind(n.to_string())
    .bind(found.vulnerability_id)
    .bind(aliases)
    .execute(sql)
    .await?;
    Ok(())
}

/// Deletes the finding of `vulnerability_id` on artifact `n`, as a rescan that no longer finds it.
pub async fn resolve(sql: &mut PgConnection, n: u32, vulnerability_id: &str) -> TestResult {
    query(
        "DELETE FROM scan.findings WHERE vulnerability_id = $2 \
         AND artifact_id = ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid",
    )
    .bind(n.to_string())
    .bind(vulnerability_id)
    .execute(sql)
    .await?;
    Ok(())
}

/// A recorded Grype DB, retrieved (activated) one hour ago; returns its version.
pub async fn grype_db(sql: &mut PgConnection) -> TestResult<String> {
    let version = "v6.1.10_2026-12-06T06:20:24Z".to_owned();
    query(
        "INSERT INTO feeds.grype_databases (version, schema_version, built, source, activated_at) \
         VALUES ($1, 'v6.1.10', '2026-12-06T06:20:24Z', 'test', now() - interval '1 hour')",
    )
    .bind(&version)
    .execute(sql)
    .await?;
    Ok(version)
}

/// Gives artifact `n` its repository and tags.
pub async fn place(sql: &mut PgConnection, n: u32, repository: &str, tags: &[&str]) -> TestResult {
    query(
        "UPDATE inventory.artifacts SET repository = $2, tags = $3 \
         WHERE id = ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid",
    )
    .bind(n.to_string())
    .bind(repository)
    .bind(tags)
    .execute(sql)
    .await?;
    Ok(())
}
