//! The finding-group reads (ARCH38): one page and the fleet-wide counts, in one read-only snapshot.

use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use super::super::Error;

/// The issues of the software in scope (the Story 2.9 rule): one row per key ID and package version.
/// Rank 0 is reserved for licence groups (Epic 7); 1-6 are critical to unrated. A place is one
/// artifact; an issue matches a status when any place has it. An issue is KEV-listed when the current
/// KEV snapshot lists any alias of any place, joined at read time (Story 4.3: no re-match).
/// NOTE: a hash join of the unnested aliases; a probe per finding cost about 1 s at 39k findings (JIT).
/// NOTE: no decision before Story 5.3, so `status` is fixed.
/// `artifact` is the placeholder of the artifact filter: `on_artifact` is NULL without one.
fn listed(artifact: &str) -> String {
    format!(
        "WITH snapshot_ids AS (SELECT max(id) FILTER (WHERE source = 'kev') AS kev, \
     max(id) FILTER (WHERE source = 'epss') AS epss FROM enrichment.snapshots), \
     kev_findings AS (SELECT DISTINCT f.artifact_id, f.vulnerability_id, f.package_id \
     FROM scan.findings f CROSS JOIN LATERAL unnest(f.aliases) AS alias \
     JOIN enrichment.kev k ON k.cve_id = alias WHERE k.snapshot_id = (SELECT kev FROM snapshot_ids)), \
     places AS (SELECT f.artifact_id, f.vulnerability_id, f.package_type, \
     f.package_name, f.package_version, min({RANK}) AS rank, 'vulnerability'::text AS kind, \
     bool_or(l.artifact_id IS NOT NULL) AS kev, 'untriaged'::text AS status \
     FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
     LEFT JOIN kev_findings l ON l.artifact_id = f.artifact_id \
     AND l.vulnerability_id = f.vulnerability_id AND l.package_id = f.package_id \
     WHERE a.removed_at IS NULL AND a.connection_id IS NOT NULL \
     GROUP BY f.artifact_id, f.vulnerability_id, f.package_type, f.package_name, f.package_version), \
     grouped AS (SELECT vulnerability_id, package_type, package_name, package_version, \
     min(kind) AS kind, min(rank)::int4 AS rank, bool_or(kev) AS kev, count(*) AS places, \
     bool_or(status = 'untriaged') AS untriaged, bool_or(status = 'not_affected') AS not_affected, \
     bool_or(status = 'mitigated') AS mitigated, bool_or(status = 'accepted') AS accepted, \
     bool_or(status = 'fix_planned') AS fix_planned, \
     bool_or(artifact_id = {artifact}::uuid) AS on_artifact \
     FROM places GROUP BY vulnerability_id, package_type, package_name, package_version), \
     listed AS (SELECT *, (CASE WHEN kev THEN 0 ELSE 1 END)::int4 AS kev_rank, \
     'untriaged'::text AS triage_status, untriaged AND (kind = 'license_violation' \
     OR (kind = 'vulnerability' AND (kev OR rank = 1))) AS needs_attention FROM grouped) "
    )
}

/// A finding's severity as its rank: 1 critical to 6 unrated.
const RANK: &str = "CASE f.severity WHEN 'critical' THEN 1 WHEN 'high' THEN 2 \
     WHEN 'medium' THEN 3 WHEN 'low' THEN 4 WHEN 'negligible' THEN 5 ELSE 6 END";

/// The places in scope of the page's issue `g`, for the lookups below.
const PLACES_OF: &str = "f.vulnerability_id = g.vulnerability_id AND f.package_type = g.package_type \
     AND f.package_name = g.package_name AND f.package_version = g.package_version \
     AND a.removed_at IS NULL AND a.connection_id IS NOT NULL";

/// Where a page starts: the sort key of the last issue of the previous page.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct After {
    pub rank: i32,
    pub kev_rank: i32,
    pub places: i64,
    pub vulnerability_id: String,
    pub name: String,
    pub version: String,
    pub package_type: String,
}

/// One issue as the list reads it.
#[derive(Debug, sqlx::FromRow)]
pub struct Row {
    pub vulnerability_id: String,
    pub package_type: String,
    pub package_name: String,
    pub package_version: String,
    pub rank: i32,
    pub kev: bool,
    pub kev_rank: i32,
    pub places: i64,
    pub triage_status: String,
    pub needs_attention: bool,
    pub purl: Option<String>,
    pub description: Option<String>,
    pub fix_state: String,
    pub fix_versions: Vec<String>,
    pub retrieved_us: Option<i64>,
    /// The representative place's CVSS entries as stored JSON; None: scanned before Story 4.3.
    pub cvss: Option<String>,
    pub place_name: String,
    pub place_version: Option<String>,
    /// Every alias of every place, sorted.
    pub aliases: Vec<String>,
    /// What found the places (`grype_db`, `osv`), sorted.
    pub sources: Vec<String>,
    pub kev_added: Option<String>,
    pub kev_version: Option<String>,
    pub kev_retrieved_us: Option<i64>,
    pub epss_value: Option<f64>,
    pub epss_id: Option<String>,
    pub epss_version: Option<String>,
    pub epss_retrieved_us: Option<i64>,
    pub cna_id: Option<String>,
    pub cna_assigner: Option<String>,
    pub cna_description: Option<String>,
    /// The CNA's CVSS entries as stored JSON.
    pub cna_cvss: Option<String>,
    pub cna_version: Option<String>,
    pub cna_retrieved_us: Option<i64>,
    pub osv_id: Option<String>,
    pub osv_summary: Option<String>,
    pub osv_details: Option<String>,
    /// The OSV `severity[]` as stored JSON.
    pub osv_severity: Option<String>,
    pub osv_version: Option<String>,
    pub osv_retrieved_us: Option<i64>,
}

impl Row {
    pub fn after(&self) -> After {
        After {
            rank: self.rank,
            kev_rank: self.kev_rank,
            places: self.places,
            vulnerability_id: self.vulnerability_id.clone(),
            name: self.package_name.clone(),
            version: self.package_version.clone(),
            package_type: self.package_type.clone(),
        }
    }
}

/// The fleet-wide counts, and the total of the list as filtered.
#[derive(Debug, Default, sqlx::FromRow)]
pub struct Counts {
    pub licence: i64,
    pub critical: i64,
    pub high: i64,
    pub medium: i64,
    pub low: i64,
    pub negligible: i64,
    pub unrated: i64,
    pub exploited: i64,
    pub untriaged: i64,
    pub not_affected: i64,
    pub mitigated: i64,
    pub accepted: i64,
    pub fix_planned: i64,
    pub open: i64,
    pub reviewed: i64,
    pub needs_attention: i64,
    pub total: i64,
}

const COUNTS: &str = "SELECT count(*) FILTER (WHERE rank = 0) AS licence, \
     count(*) FILTER (WHERE rank = 1) AS critical, count(*) FILTER (WHERE rank = 2) AS high, \
     count(*) FILTER (WHERE rank = 3) AS medium, count(*) FILTER (WHERE rank = 4) AS low, \
     count(*) FILTER (WHERE rank = 5) AS negligible, count(*) FILTER (WHERE rank = 6) AS unrated, \
     count(*) FILTER (WHERE kev AND rank = 1) AS exploited, \
     count(*) FILTER (WHERE untriaged) AS untriaged, \
     count(*) FILTER (WHERE not_affected) AS not_affected, \
     count(*) FILTER (WHERE mitigated) AS mitigated, count(*) FILTER (WHERE accepted) AS accepted, \
     count(*) FILTER (WHERE fix_planned) AS fix_planned, \
     count(*) AS open, count(*) FILTER (WHERE NOT untriaged) AS reviewed, \
     count(*) FILTER (WHERE needs_attention) AS needs_attention, \
     count(*) FILTER (WHERE (NOT $1 OR needs_attention) AND ($2::uuid IS NULL OR on_artifact)) \
     AS total FROM listed";

/// Keyset, never offset. Per row: a representative place (CVSS first, then newest evaluation), the
/// first place by name, and the KEV, EPSS, CVE List and OSV facts that join on any alias.
fn page() -> String {
    let retrieved = "floor(extract(epoch FROM s.retrieved_at) * 1000000)::bigint";
    format!(
        "page AS (SELECT * FROM listed WHERE (NOT $1 OR needs_attention) \
         AND ($10::uuid IS NULL OR on_artifact) \
         AND ($2::int4 IS NULL OR (rank, kev_rank, -places, vulnerability_id, package_name, \
         package_version, package_type) > ($2, $3, $4, $5, $6, $7, $8)) \
         ORDER BY rank, kev_rank, -places, vulnerability_id, package_name, package_version, \
         package_type LIMIT $9) \
         SELECT g.*, r.*, p.*, x.*, kv.*, ep.*, cv.*, ov.* FROM page g \
         CROSS JOIN LATERAL (SELECT split_part(split_part(f.purl, '?', 1), '#', 1) AS purl, \
         f.description, f.fix_state, f.fix_versions, f.cvss::text AS cvss, \
         floor(extract(epoch FROM d.activated_at) * 1000000)::bigint AS retrieved_us \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         JOIN scan.evaluations ev ON ev.artifact_id = f.artifact_id \
         LEFT JOIN feeds.grype_databases d ON d.version = ev.db_version WHERE {PLACES_OF} \
         ORDER BY {RANK}, (f.cvss IS NULL), ev.evaluated_at DESC, \
         f.artifact_id, f.package_id LIMIT 1) r \
         CROSS JOIN LATERAL (SELECT a.repository AS place_name, \
         coalesce(a.version, (SELECT min(tag) FROM unnest(a.tags) AS tag)) AS place_version \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {PLACES_OF} ORDER BY 1, 2 NULLS LAST, a.id LIMIT 1) p \
         CROSS JOIN LATERAL (SELECT array_agg(DISTINCT alias ORDER BY alias) AS aliases, \
         coalesce(array_agg(DISTINCT f.source ORDER BY f.source) \
         FILTER (WHERE $10::uuid IS NULL OR f.artifact_id = $10), '{{}}') AS sources \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {PLACES_OF}) x \
         LEFT JOIN LATERAL (SELECT to_char(k.date_added, 'YYYY-MM-DD') AS kev_added, \
         s.version AS kev_version, {retrieved} AS kev_retrieved_us \
         FROM enrichment.kev k JOIN enrichment.snapshots s ON s.id = k.snapshot_id \
         WHERE k.snapshot_id = (SELECT kev FROM snapshot_ids) AND k.cve_id = ANY (x.aliases) \
         ORDER BY k.date_added, k.cve_id LIMIT 1) kv ON true \
         LEFT JOIN LATERAL (SELECT e.value::float8 AS epss_value, e.cve_id AS epss_id, \
         s.version AS epss_version, {retrieved} AS epss_retrieved_us \
         FROM enrichment.epss e JOIN enrichment.snapshots s ON s.id = e.snapshot_id \
         WHERE e.snapshot_id = (SELECT epss FROM snapshot_ids) AND e.cve_id = ANY (x.aliases) \
         ORDER BY e.value DESC, e.cve_id LIMIT 1) ep ON true \
         LEFT JOIN LATERAL (SELECT c.cve_id AS cna_id, c.assigner AS cna_assigner, \
         c.description AS cna_description, c.cvss::text AS cna_cvss, s.version AS cna_version, \
         {retrieved} AS cna_retrieved_us \
         FROM enrichment.cve_records c JOIN enrichment.snapshots s ON s.id = c.snapshot_id \
         WHERE c.cve_id = ANY (x.aliases) AND c.state = 'PUBLISHED' \
         ORDER BY c.cve_id <> g.vulnerability_id, c.cve_id LIMIT 1) cv ON true \
         LEFT JOIN LATERAL (SELECT o.id AS osv_id, o.summary AS osv_summary, o.details AS osv_details, \
         o.severity::text AS osv_severity, s.version AS osv_version, {retrieved} AS osv_retrieved_us \
         FROM enrichment.osv_records o JOIN enrichment.snapshots s ON s.id = o.snapshot_id \
         WHERE o.keys && x.aliases AND o.withdrawn IS NULL \
         ORDER BY o.id <> ALL (x.aliases), o.id LIKE 'CVE-%', o.id LIMIT 1) ov ON true \
         ORDER BY g.rank, g.kev_rank, -g.places, g.vulnerability_id, g.package_name, \
         g.package_version, g.package_type"
    )
}

/// One page after `after` (the first without one) and the counts, read in one snapshot.
/// ponytail: groups are computed per request; a materialised read model is the upgrade if Story 2.13 misses p95.
pub async fn read(
    pool: &PgPool,
    after: Option<&After>,
    limit: i64,
    needs_attention: bool,
    artifact: Option<Uuid>,
) -> Result<(Vec<Row>, Counts), Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let counts = sqlx::query_as(AssertSqlSafe(format!("{}{COUNTS}", listed("$2"))))
        .bind(needs_attention)
        .bind(artifact)
        .fetch_one(&mut *transaction)
        .await?;
    let rows = sqlx::query_as(AssertSqlSafe(format!("{}, {}", listed("$10"), page())))
        .bind(needs_attention)
        .bind(after.map(|after| after.rank))
        .bind(after.map(|after| after.kev_rank))
        .bind(after.map(|after| -after.places))
        .bind(after.map(|after| after.vulnerability_id.as_str()))
        .bind(after.map(|after| after.name.as_str()))
        .bind(after.map(|after| after.version.as_str()))
        .bind(after.map(|after| after.package_type.as_str()))
        .bind(limit)
        .bind(artifact)
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok((rows, counts))
}
