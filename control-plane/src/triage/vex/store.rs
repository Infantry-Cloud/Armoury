//! The statements in SQL: every finding in scope that has a decision, with its software, in one query.

use sqlx::{AssertSqlSafe, FromRow, PgPool};
use uuid::Uuid;

use super::{
    super::{
        Applied,
        store::{applied, columns, decided},
    },
    Error, Statement,
    product::{Artifact, Package, Software},
};
use crate::enrichment::records::IN_SCOPE;

/// One finding of one package in one piece of software.
#[derive(Debug, FromRow)]
struct Row {
    #[sqlx(flatten)]
    artifact: Artifact,
    purl_shared: bool,
    vulnerability_id: String,
    package_type: String,
    package_name: String,
    package_version: String,
    purl: Option<String>,
    fix_state: String,
    fix_versions: Vec<String>,
    /// Every alias of every place, sorted.
    aliases: Vec<String>,
    #[sqlx(flatten)]
    decision: Applied,
    decision_seq: i64,
}

/// The statements about `software`, or about the fleet, ordered by vulnerability, package and software.
pub async fn statements(pool: &PgPool, software: Option<Uuid>) -> Result<Vec<Statement>, Error> {
    let key = "vulnerability_id, package_type, package_name, package_version";
    // The name in the purl, as `pypi_name` writes it.
    let named = "CASE a.ecosystem WHEN 'pypi' THEN lower(regexp_replace(a.repository, '[-_.]+', '-', 'g')) \
                 ELSE a.repository END";
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "WITH {decided}, \
         named AS (SELECT {key}, array_agg(DISTINCT alias ORDER BY alias) AS aliases \
         FROM (SELECT DISTINCT {key} FROM decided) k JOIN scan.findings f USING ({key}) \
         JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {IN_SCOPE} GROUP BY {key}), \
         shared AS (SELECT a.ecosystem, {named} AS name, a.version FROM inventory.artifacts a \
         WHERE a.ecosystem IS NOT NULL AND {IN_SCOPE} \
         GROUP BY a.ecosystem, {named}, a.version HAVING count(DISTINCT a.digest) > 1) \
         SELECT f.vulnerability_id, f.package_type, f.package_name, f.package_version, \
         f.artifact_id, a.artifact_type, a.repository, a.digest, a.ecosystem, \
         a.version, c.url, (a.ecosystem, {named}, a.version) IN (TABLE shared) IS TRUE AS purl_shared, \
         f.purl, f.fix_state, f.fix_versions, n.aliases, {columns}, d.entry_seq AS decision_seq \
         FROM named n JOIN scan.findings f USING ({key}) \
         JOIN inventory.artifacts a ON a.id = f.artifact_id \
         JOIN inventory.connections c ON c.id = a.connection_id \
         {applied} JOIN triage.decisions d ON d.id = coalesce(own.decision_id, wide.decision_id) \
         WHERE {IN_SCOPE} AND ($1::uuid IS NULL OR f.artifact_id = $1) \
         ORDER BY f.vulnerability_id, f.package_name, f.package_version, f.package_type, \
         a.repository, a.version, f.artifact_id, f.package_id",
        columns = columns(),
        decided = decided(),
        applied = applied("f"),
    )))
    .bind(software)
    .fetch_all(pool)
    .await?;
    folded(rows)
}

/// Whether a piece of software in scope has this ID.
pub async fn in_scope(pool: &PgPool, software: Uuid) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM inventory.artifacts a WHERE a.id = $1 AND {IN_SCOPE})"
    )))
    .bind(software)
    .fetch_one(pool)
    .await?)
}

/// One statement for the rows of one finding in one piece of software, which follow each other.
fn folded(rows: Vec<Row>) -> Result<Vec<Statement>, Error> {
    let mut statements: Vec<Statement> = Vec::new();
    for row in rows {
        // NOTE: Applied is empty only without a decision, and the query joins one.
        let Some(decision) = row.decision.0 else {
            continue;
        };
        let package = Package::new(
            row.package_type,
            row.package_name,
            row.package_version,
            row.purl.as_deref(),
        );
        // The fix as the review panel reads it: versions count only in the state `fixed`.
        let fixed_in = if row.fix_state == "fixed" {
            row.fix_versions
        } else {
            Vec::new()
        };
        if let Some(last) = statements.last_mut()
            && last.is_about(&row.vulnerability_id, row.artifact.artifact_id, &package)
        {
            add_new(&mut last.packages, vec![package]);
            add_new(&mut last.fixed_in, fixed_in);
            continue;
        }
        let mut aliases = row.aliases;
        aliases.retain(|alias| *alias != row.vulnerability_id);
        statements.push(Statement {
            vulnerability_id: row.vulnerability_id,
            aliases,
            software: Software::try_from(row.artifact)?,
            purl_shared: row.purl_shared,
            packages: vec![package],
            fixed_in,
            decision: decision.model()?,
            decision_seq: row.decision_seq,
        });
    }
    Ok(statements)
}

impl Statement {
    /// Whether it states the finding of `package` (by type, name and version) in `software`.
    fn is_about(&self, vulnerability_id: &str, software: Uuid, package: &Package) -> bool {
        self.vulnerability_id == vulnerability_id
            && self.software.id == software
            && self.packages.first().is_some_and(|first| {
                (&first.package_type, &first.name, &first.version)
                    == (&package.package_type, &package.name, &package.version)
            })
    }
}

fn add_new<T: PartialEq>(list: &mut Vec<T>, more: Vec<T>) {
    for item in more {
        if !list.contains(&item) {
            list.push(item);
        }
    }
}
