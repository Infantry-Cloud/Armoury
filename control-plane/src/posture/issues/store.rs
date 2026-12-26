//! The finding-group reads (ARCH38), each in one read-only snapshot: a page with the fleet-wide counts,
//! or one issue with its position in the order.

use armoury_httpapi::models::{FindingKind, SeverityGroup, TriageStatus, VendorClaim};
use sqlx::{
    AssertSqlSafe, PgConnection, PgPool, Postgres, Transaction, postgres::PgArguments,
    query::QueryAs,
};
use uuid::Uuid;

use super::{
    super::Error,
    counts::{self, Counts},
    rank_of,
    row::{Row, id, select},
};
use crate::{
    enrichment::records::IN_SCOPE,
    ranking::order::{SEVERITY_RANK, after, at_or_before, order_by, ranked},
    triage,
};

/// The issues of the software in scope (the Story 2.9 rule), ranked: one row per key ID and package
/// version. A place is one artifact; an issue matches a status when any place has it. KEV and EPSS
/// join on any alias of any place at read time (Story 4.3: no re-match).
/// NOTE: findings share few alias lists, so each distinct one is joined once; a probe per finding
/// cost about 1 s at 39k findings (JIT).
/// A place has the status of its own decision, else the finding-wide one (Story 5.8); `triage_status` is
/// the finding-wide status, and `artifact_status` that of the place on `artifact`.
/// `artifact` and `search` are filters, each a placeholder or `NULL`: `on_artifact` is NULL without the
/// first, `matches` true without the second. `strpos`, never a pattern, so `%` and `_` are characters.
fn listed(artifact: &str, search: &str) -> String {
    let (ranked, decided, applied) = (ranked("grouped"), triage::decided(), triage::applied("p"));
    format!(
        "WITH snapshot_ids AS (SELECT max(id) FILTER (WHERE source = 'kev') AS kev, \
     max(id) FILTER (WHERE source = 'epss') AS epss FROM enrichment.snapshots), \
     alias_lists AS (SELECT d.aliases, bool_or(k.cve_id IS NOT NULL) AS kev, max(e.value) AS epss, \
     bool_or(strpos(lower(alias), lower({search}::text)) > 0) AS matches \
     FROM (SELECT DISTINCT aliases FROM scan.findings) d CROSS JOIN LATERAL unnest(d.aliases) AS alias \
     LEFT JOIN enrichment.kev k ON k.snapshot_id = (SELECT kev FROM snapshot_ids) \
     AND k.cve_id = alias \
     LEFT JOIN enrichment.epss e ON e.snapshot_id = (SELECT epss FROM snapshot_ids) \
     AND e.cve_id = alias GROUP BY d.aliases), \
     places AS (SELECT f.artifact_id, f.vulnerability_id, f.package_type, \
     f.package_name, f.package_version, min({SEVERITY_RANK}) AS severity_rank, \
     coalesce(bool_or(l.kev), false) AS kev, max(l.epss) AS epss, \
     bool_or(l.matches) AS alias_matches, 'vulnerability'::text AS kind \
     FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
     LEFT JOIN alias_lists l ON l.aliases = f.aliases \
     WHERE a.removed_at IS NULL AND a.connection_id IS NOT NULL \
     GROUP BY f.artifact_id, f.vulnerability_id, f.package_type, f.package_name, f.package_version), \
     {decided}, \
     grouped AS (SELECT vulnerability_id, package_type, package_name, package_version, \
     min(kind) AS kind, min(severity_rank) AS severity_rank, bool_or(kev) AS kev, \
     max(epss) AS epss, count(*) AS places, \
     bool_or(status = 'untriaged') AS untriaged, bool_or(status = 'not_affected') AS not_affected, \
     bool_or(status = 'mitigated') AS mitigated, bool_or(status = 'accepted') AS accepted, \
     bool_or(status = 'fix_planned') AS fix_planned, bool_or(status <> 'untriaged') AS has_decision, \
     min(wide_status) AS triage_status, count(own_status) AS own_decisions, \
     count(*) FILTER (WHERE own_status <> wide_status) AS mixed, \
     bool_or(artifact_id = {artifact}::uuid) AS on_artifact, \
     min(status) FILTER (WHERE artifact_id = {artifact}::uuid) AS artifact_status, \
     ({search}::text IS NULL OR coalesce(bool_or(alias_matches), false) \
     OR strpos(lower(package_name || ' ' || package_version), lower({search}::text)) > 0 \
     OR strpos(lower(package_name || '@' || package_version), lower({search}::text)) > 0) \
     AS matches \
     FROM (SELECT p.*, own.status AS own_status, coalesce(wide.status, 'untriaged') AS wide_status, \
     coalesce(own.status, wide.status, 'untriaged') AS status FROM places p {applied}) p GROUP BY vulnerability_id, package_type, package_name, package_version), \
     ranked AS ({ranked}), \
     listed AS (SELECT *, untriaged AND (kind = 'license_violation' \
     OR (kind = 'vulnerability' AND (kev OR rank = 1))) AS needs_attention FROM ranked) "
    )
}

/// Where a page starts: the sort key of the last issue of the previous page.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct After {
    pub rank: i32,
    pub lead_rank: i32,
    /// A decimal from -1 to 1 as text, so the cursor holds it exactly.
    pub epss_rank: String,
    pub places: i64,
    pub vulnerability_id: String,
    pub name: String,
    pub version: String,
    pub package_type: String,
}

impl Row {
    pub fn after(&self) -> After {
        After {
            rank: self.rank,
            lead_rank: self.lead_rank,
            epss_rank: self.epss_key.clone(),
            places: self.places,
            vulnerability_id: self.vulnerability_id.clone(),
            name: self.package_name.clone(),
            version: self.package_version.clone(),
            package_type: self.package_type.clone(),
        }
    }
}

/// The filters of the list; every one given must hold.
#[derive(Clone, Debug, Default)]
pub struct Filters {
    pub needs_attention: bool,
    pub artifact: Option<Uuid>,
    pub kind: Option<FindingKind>,
    pub status: Option<TriageStatus>,
    pub group: Option<SeverityGroup>,
    /// A literal part of the name and version or of an alias; never blank, never with NUL.
    pub search: Option<String>,
}

/// The filters as SQL on a row of `listed`, over the placeholders that `bind` fills: `$1` to `$6`.
pub const SEARCH: &str = "(matches AND ($2::uuid IS NULL OR on_artifact))";
pub const KIND: &str =
    "($3::text IS NULL OR (kind = 'vulnerability') = ($3::text = 'vulnerability'))";
/// An issue has a status when any of its places has it; of one piece of software, when that one has it.
pub const STATUS: &str = "((NOT $1::bool OR needs_attention) AND ($4::text IS NULL \
     OR CASE WHEN $2::uuid IS NOT NULL THEN artifact_status = $4::text ELSE CASE $4::text WHEN 'untriaged' THEN untriaged WHEN 'not_affected' THEN not_affected \
     WHEN 'mitigated' THEN mitigated WHEN 'accepted' THEN accepted \
     WHEN 'fix_planned' THEN fix_planned END END))";
/// `at_software` when the list is of one piece of software, else `at_any_place`.
pub fn here(at_software: &str, at_any_place: &str) -> String {
    format!("CASE WHEN $2::uuid IS NULL THEN {at_any_place} ELSE {at_software} END")
}
pub const GROUP: &str = "($5::int4 IS NULL OR rank = $5::int4)";

fn bind<'q, T>(
    query: QueryAs<'q, Postgres, T, PgArguments>,
    filters: &'q Filters,
) -> QueryAs<'q, Postgres, T, PgArguments> {
    query
        .bind(filters.needs_attention)
        .bind(filters.artifact)
        .bind(filters.kind.map(|kind| kind.to_string()))
        .bind(filters.status.map(|status| status.to_string()))
        .bind(filters.group.map(rank_of))
        .bind(filters.search.as_deref())
}

/// Keyset, never offset: the page after the key in `$7` to `$14`.
fn page() -> String {
    format!(
        "page AS (SELECT * FROM listed l WHERE {SEARCH} AND {KIND} AND {STATUS} AND {GROUP} \
         AND ($7::int4 IS NULL OR {after}) ORDER BY {order} LIMIT $15) {select}",
        after = after("l", 7),
        order = order_by("l"),
        select = select("$2"),
    )
}

/// A read-only transaction whose statements all see one snapshot.
async fn snapshot(pool: &PgPool) -> Result<Transaction<'static, Postgres>, Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    Ok(transaction)
}

/// One page after `after` (the first without one) and the counts, read in one snapshot.
/// ponytail: groups are computed per request; a materialised read model is the upgrade if Story 2.13 misses p95.
pub async fn read(
    pool: &PgPool,
    after: Option<&After>,
    limit: i64,
    filters: &Filters,
) -> Result<(Vec<Row>, Counts), Error> {
    let listed = listed("$2", "$6");
    let count = format!("{listed}{}", counts::select());
    let list = format!("{listed}, {}", page());
    let mut transaction = snapshot(pool).await?;
    let counts = bind(sqlx::query_as(AssertSqlSafe(count)), filters)
        .fetch_one(&mut *transaction)
        .await?;
    let rows = bind(sqlx::query_as(AssertSqlSafe(list)), filters)
        .bind(after.map(|after| after.rank))
        .bind(after.map(|after| after.lead_rank))
        .bind(after.map(|after| after.epss_rank.as_str()))
        .bind(after.map(|after| after.places))
        .bind(after.map(|after| after.vulnerability_id.as_str()))
        .bind(after.map(|after| after.name.as_str()))
        .bind(after.map(|after| after.version.as_str()))
        .bind(after.map(|after| after.package_type.as_str()))
        .bind(limit)
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok((rows, counts))
}

/// The snapshot of an enrichment source that the order reads; None before the first one.
#[derive(Debug, sqlx::FromRow)]
pub struct Snapshot {
    pub version: String,
    pub retrieved_us: i64,
}

/// One issue with its position in its group, from the same sorted rows, and the snapshots they joined.
#[derive(Debug)]
pub struct One {
    pub row: Row,
    /// Every decision on the issue, the newest first.
    pub decisions: Vec<triage::Decision>,
    /// What vendors say about it now; it changes nothing else here.
    pub vendor_claims: Vec<VendorClaim>,
    pub position: i64,
    pub group_size: i64,
    pub kev: Option<Snapshot>,
    pub epss: Option<Snapshot>,
    /// When its place that was checked longest ago was checked.
    pub checked_us: i64,
}

#[derive(sqlx::FromRow)]
struct Placed {
    #[sqlx(flatten)]
    row: Row,
    position: i64,
    group_size: i64,
}

/// The issue with this ID, over all the issues in scope; None when the list has no such issue.
pub async fn read_one(pool: &PgPool, issue: &str) -> Result<Option<One>, Error> {
    let query = format!(
        "{listed}, page AS (SELECT t.*, \
         (SELECT count(*) FROM listed l WHERE {before}) AS position, \
         (SELECT count(*) FROM listed l WHERE l.rank = t.rank) AS group_size \
         FROM listed t WHERE {id} = $1) {select}",
        listed = listed("NULL", "NULL"),
        before = at_or_before("l", "t"),
        id = id("t"),
        select = select("NULL"),
    );
    let mut transaction = snapshot(pool).await?;
    let placed: Option<Placed> = sqlx::query_as(AssertSqlSafe(query))
        .bind(issue)
        .fetch_optional(&mut *transaction)
        .await?;
    let Some(placed) = placed else {
        return Ok(None);
    };
    let package = triage::Package {
        package_type: placed.row.package_type.clone(),
        package_name: placed.row.package_name.clone(),
        package_version: placed.row.package_version.clone(),
    };
    let decisions = triage::attached(&mut transaction, &package, &placed.row.aliases).await?;
    let vendor_claims = triage::vendor_claims(
        &mut transaction,
        &placed.row.vulnerability_id,
        &package,
        &placed.row.aliases,
    )
    .await?;
    let kev = current(&mut transaction, "kev").await?;
    let epss = current(&mut transaction, "epss").await?;
    let checked_us = checked(&mut transaction, &placed.row).await?;
    transaction.commit().await?;
    Ok(Some(One {
        row: placed.row,
        decisions,
        vendor_claims,
        position: placed.position,
        group_size: placed.group_size,
        kev,
        epss,
        checked_us,
    }))
}

/// The oldest evaluation of the issue's places in scope; `select` gives only an issue with one.
async fn checked(sql: &mut PgConnection, issue: &Row) -> Result<i64, Error> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT floor(extract(epoch FROM min(ev.evaluated_at)) * 1000000)::bigint \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         JOIN scan.evaluations ev ON ev.artifact_id = f.artifact_id WHERE {IN_SCOPE} \
         AND f.vulnerability_id = $1 AND f.package_type = $2 AND f.package_name = $3 \
         AND f.package_version = $4"
    )))
    .bind(&issue.vulnerability_id)
    .bind(&issue.package_type)
    .bind(&issue.package_name)
    .bind(&issue.package_version)
    .fetch_one(sql)
    .await?)
}

async fn current(sql: &mut PgConnection, source: &str) -> Result<Option<Snapshot>, Error> {
    Ok(sqlx::query_as(
        "SELECT version, floor(extract(epoch FROM retrieved_at) * 1000000)::bigint AS retrieved_us \
         FROM enrichment.snapshots WHERE source = $1 ORDER BY id DESC LIMIT 1",
    )
    .bind(source)
    .fetch_optional(sql)
    .await?)
}
