//! The decisions in SQL: which ones attach to an issue and which one applies at each place.

use armoury_httpapi::models;
use sqlx::{AssertSqlSafe, FromRow, PgConnection, Row as _, postgres::PgRow};
use uuid::Uuid;

use super::{Error, places::PLACE_VERSION};
use crate::{enrichment::records::IN_SCOPE, posture::issue_id};

/// A decision `d` as `Decision` reads it.
pub(super) fn columns() -> String {
    let of_software = |value: &str| {
        format!("(SELECT {value} FROM inventory.artifacts a WHERE a.id = d.artifact_id)")
    };
    format!(
        "d.id AS decision_id, d.status AS decision_status, \
         d.justification AS decision_justification, d.scope AS decision_scope, \
         d.artifact_id AS decision_artifact_id, {} AS decision_software, \
         {} AS decision_software_version, \
         d.vulnerability_id AS decision_vulnerability_id, d.user_name AS decision_author, \
         floor(extract(epoch FROM d.decided_at) * 1000000)::bigint AS decision_us",
        of_software("a.repository"),
        of_software(PLACE_VERSION),
    )
}

/// One stored decision, as `columns` reads it.
#[derive(Clone, Debug, FromRow)]
pub struct Decision {
    pub(super) decision_id: Uuid,
    pub(super) decision_status: String,
    decision_justification: Option<String>,
    decision_scope: String,
    /// The one piece of software that it covers, with its name and version now; None: every place.
    pub(super) decision_artifact_id: Option<Uuid>,
    decision_software: Option<String>,
    decision_software_version: Option<String>,
    decision_vulnerability_id: String,
    decision_author: String,
    decision_us: i64,
}

impl Decision {
    pub fn model(self) -> Result<models::TriageDecision, Error> {
        let decided_at = jiff::Timestamp::from_microsecond(self.decision_us)
            .map_err(|_| Error::Time(self.decision_us))?;
        let mut decision = models::TriageDecision::new(
            self.decision_id,
            self.decision_status.parse().map_err(Error::Value)?,
            self.decision_scope.parse().map_err(Error::Value)?,
            self.decision_vulnerability_id,
            self.decision_author,
            decided_at,
        );
        decision.justification = self.decision_justification;
        decision.artifact_id = self.decision_artifact_id;
        decision.software = self.decision_software.map(|name| {
            let mut software = models::FindingPlace::new(name);
            software.version = self.decision_software_version;
            software
        });
        Ok(decision)
    }
}

/// The finding-wide decision of an issue, from the columns of `current`; None: not reviewed yet.
#[derive(Debug)]
pub struct Applied(pub Option<Decision>);

impl FromRow<'_, PgRow> for Applied {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self(
            match row.try_get::<Option<Uuid>, _>("decision_id")? {
                Some(_) => Some(Decision::from_row(row)?),
                None => None,
            },
        ))
    }
}

/// The package version of an issue.
#[derive(Debug, FromRow)]
pub struct Package {
    pub package_type: String,
    pub package_name: String,
    pub package_version: String,
}

/// The CTE `decided`: the latest decision of each scope on each issue, by the issue's key and the
/// `artifact_id` of the software that the decision is about (NULL: finding-wide).
/// It attaches to every issue of its package with its vulnerability ID as an alias of any place in scope.
/// NOTE: each alias list of an issue joins once; a join per place costs places x own decisions.
pub fn decided() -> String {
    let key = "f.vulnerability_id, f.package_type, f.package_name, f.package_version";
    format!(
        "decided AS (SELECT DISTINCT ON ({key}, d.artifact_id) {key}, d.artifact_id, d.status, \
         d.id AS decision_id FROM triage.decisions d \
         JOIN (SELECT DISTINCT {key}, f.aliases FROM scan.findings f \
         JOIN inventory.artifacts a ON a.id = f.artifact_id WHERE {IN_SCOPE} \
         AND (f.package_type, f.package_name, f.package_version) IN \
         (SELECT package_type, package_name, package_version FROM triage.decisions)) f \
         ON f.aliases @> ARRAY[d.vulnerability_id] \
         AND f.package_type = d.package_type AND f.package_name = d.package_name \
         AND f.package_version = d.package_version \
         ORDER BY {key}, d.artifact_id, d.entry_seq DESC)"
    )
}

/// Joins `decided` to the place `place` (a finding's key and its `artifact_id`): `wide` is the
/// finding-wide decision and `own` that of the software, which applies when there is one.
pub fn applied(place: &str) -> String {
    let same = |decision: &str| {
        [
            "vulnerability_id",
            "package_type",
            "package_name",
            "package_version",
        ]
        .map(|column| format!("{decision}.{column} = {place}.{column}"))
        .join(" AND ")
    };
    format!(
        "LEFT JOIN decided wide ON {} AND wide.artifact_id IS NULL \
         LEFT JOIN decided own ON {} AND own.artifact_id = {place}.artifact_id",
        same("wide"),
        same("own"),
    )
}

/// The finding-wide decision of the issue `issue`, whose aliases of every place are `aliases`.
pub fn current(issue: &str, aliases: &str) -> String {
    format!(
        "SELECT {columns} FROM triage.decisions d WHERE d.artifact_id IS NULL \
         AND d.vulnerability_id = ANY ({aliases}) \
         AND d.package_type = {issue}.package_type AND d.package_name = {issue}.package_name \
         AND d.package_version = {issue}.package_version ORDER BY d.entry_seq DESC LIMIT 1",
        columns = columns(),
    )
}

/// Every decision of both scopes on the issue of `package` with `aliases` (of every place), newest first.
pub async fn attached(
    sql: &mut PgConnection,
    package: &Package,
    aliases: &[String],
) -> sqlx::Result<Vec<Decision>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns} FROM triage.decisions d WHERE d.vulnerability_id = ANY ($1) \
         AND d.package_type = $2 AND d.package_name = $3 AND d.package_version = $4 \
         ORDER BY d.entry_seq DESC",
        columns = columns(),
    )))
    .bind(aliases)
    .bind(&package.package_type)
    .bind(&package.package_name)
    .bind(&package.package_version)
    .fetch_all(sql)
    .await
}

/// The key of an issue in scope.
#[derive(FromRow)]
pub(super) struct Issue {
    pub(super) vulnerability_id: String,
    #[sqlx(flatten)]
    pub(super) package: Package,
}

/// The ledger subjects of the decisions that apply to the issue in scope with this ID; none without one.
/// A decision made under an earlier key ID has the subject of that ID.
pub async fn subjects(sql: &mut PgConnection, issue_id: &str) -> sqlx::Result<Vec<String>> {
    let Some(issue) = issue(&mut *sql, issue_id).await? else {
        return Ok(Vec::new());
    };
    let aliases = aliases(&mut *sql, &issue).await?;
    let entries: Vec<Uuid> = attached(&mut *sql, &issue.package, &aliases)
        .await?
        .into_iter()
        .map(|decision| decision.decision_id)
        .collect();
    sqlx::query_scalar("SELECT DISTINCT subject FROM evidence.ledger WHERE id = ANY ($1)")
        .bind(entries)
        .fetch_all(sql)
        .await
}

/// The issue in scope with this ID: the ID is a hash of the key, so it compares each finding's.
pub(super) async fn issue(sql: &mut PgConnection, id: &str) -> sqlx::Result<Option<Issue>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT f.vulnerability_id, f.package_type, f.package_name, f.package_version \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {IN_SCOPE} AND {} = $1 LIMIT 1",
        issue_id("f")
    )))
    .bind(id)
    .fetch_optional(sql)
    .await
}

/// Every alias of every place in scope of `issue`.
pub(super) async fn aliases(sql: &mut PgConnection, issue: &Issue) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT DISTINCT alias FROM scan.findings f \
         JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {IN_SCOPE} \
         AND f.vulnerability_id = $1 AND f.package_type = $2 AND f.package_name = $3 \
         AND f.package_version = $4"
    )))
    .bind(&issue.vulnerability_id)
    .bind(&issue.package.package_type)
    .bind(&issue.package.package_name)
    .bind(&issue.package.package_version)
    .fetch_all(sql)
    .await
}
