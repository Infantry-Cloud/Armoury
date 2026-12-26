//! One issue as the list and the detail read it (ARCH38): its ID in SQL and the lookups of a page's rows.

use crate::{
    ranking::order::{SEVERITY_RANK, order_by},
    triage::{self, PLACE_VERSION},
};

/// One issue as `select` reads it.
#[derive(Debug, sqlx::FromRow)]
pub struct Row {
    pub id: String,
    pub vulnerability_id: String,
    pub package_type: String,
    pub package_name: String,
    pub package_version: String,
    pub rank: i32,
    pub kev: bool,
    pub lead_rank: i32,
    /// `epss_rank` as text: the exact decimal the order compares.
    pub epss_key: String,
    pub places: i64,
    /// The finding-wide status.
    pub triage_status: String,
    /// The places whose own decision has another status, and those with their own decision.
    pub mixed: i64,
    pub own_decisions: i64,
    /// The status at the software that the list is about; None: the list is not of one.
    pub artifact_status: Option<String>,
    /// The decision that gives `triage_status`.
    #[sqlx(flatten)]
    pub decision: triage::Applied,
    pub needs_attention: bool,
    pub purl: Option<String>,
    pub description: Option<String>,
    pub fix_state: String,
    pub fix_versions: Vec<String>,
    pub retrieved_us: Option<i64>,
    /// What found the representative place, whose severity the issue has: `grype_db` or `osv`.
    pub severity_by: String,
    /// The record of that severity; None: not rated.
    pub severity_source: Option<String>,
    pub db_version: Option<String>,
    /// The snapshot of that record when it is an OSV one.
    pub severity_osv_version: Option<String>,
    pub severity_osv_retrieved_us: Option<i64>,
    /// The representative place's CVSS entries as stored JSON; None: scanned before Story 4.3.
    pub cvss: Option<String>,
    pub place_name: String,
    pub place_version: Option<String>,
    /// Every alias of every place, sorted.
    pub aliases: Vec<String>,
    /// What found the places (`grype_db`, `osv`), sorted.
    pub sources: Vec<String>,
    /// The listed alias that `kev_added` is for.
    pub kev_id: Option<String>,
    pub kev_added: Option<String>,
    pub kev_version: Option<String>,
    pub kev_retrieved_us: Option<i64>,
    pub epss_value: Option<f64>,
    /// The same value as the exact decimal of its entry: the highest, which the order compares.
    pub epss_text: Option<String>,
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

/// The ID of the issue `alias`: 128 bits of the SHA-256 of its key as a JSON array. Stable while the
/// key ID and package version stay the same; a hash, so it fits a URL.
pub fn id(alias: &str) -> String {
    format!(
        "left(encode(sha256(convert_to(array_to_json(ARRAY[{alias}.vulnerability_id, \
         {alias}.package_type, {alias}.package_name, {alias}.package_version])::text, 'UTF8')), \
         'hex'), 32)"
    )
}

/// The places in scope of the page's issue `g`, for the lookups below.
const PLACES_OF: &str = "f.vulnerability_id = g.vulnerability_id AND f.package_type = g.package_type \
     AND f.package_name = g.package_name AND f.package_version = g.package_version \
     AND a.removed_at IS NULL AND a.connection_id IS NOT NULL";

/// Reads the ranked issues of the relation `page` in order, each with its representative place, its
/// first place and the facts that join on any alias. `artifact` is a placeholder or `NULL`.
pub fn select(artifact: &str) -> String {
    let retrieved = "floor(extract(epoch FROM s.retrieved_at) * 1000000)::bigint";
    let (id, order) = (id("g"), order_by("g"));
    let decision = triage::current("g", "x.aliases");
    format!(
        "SELECT g.*, {id} AS id, g.epss_rank::text AS epss_key, \
         r.*, sv.*, p.*, x.*, dc.*, kv.*, ep.*, cv.*, ov.* FROM page g \
         CROSS JOIN LATERAL (SELECT split_part(split_part(f.purl, '?', 1), '#', 1) AS purl, \
         f.description, f.fix_state, f.fix_versions, f.cvss::text AS cvss, \
         f.source AS severity_by, f.severity_source, ev.db_version, \
         floor(extract(epoch FROM d.activated_at) * 1000000)::bigint AS retrieved_us \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         JOIN scan.evaluations ev ON ev.artifact_id = f.artifact_id \
         LEFT JOIN feeds.grype_databases d ON d.version = ev.db_version WHERE {PLACES_OF} \
         ORDER BY {SEVERITY_RANK}, (f.cvss IS NULL), ev.evaluated_at DESC, \
         f.artifact_id, f.package_id LIMIT 1) r \
         LEFT JOIN LATERAL (SELECT s.version AS severity_osv_version, \
         {retrieved} AS severity_osv_retrieved_us \
         FROM enrichment.osv_records o JOIN enrichment.snapshots s ON s.id = o.snapshot_id \
         WHERE r.severity_by = 'osv' AND o.id = r.severity_source) sv ON true \
         CROSS JOIN LATERAL (SELECT a.repository AS place_name, \
         {PLACE_VERSION} AS place_version \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         WHERE {PLACES_OF} ORDER BY 1, 2 NULLS LAST, a.id LIMIT 1) p \
         CROSS JOIN LATERAL (SELECT array_agg(DISTINCT alias ORDER BY alias) AS aliases, \
         coalesce(array_agg(DISTINCT f.source ORDER BY f.source) \
         FILTER (WHERE {artifact}::uuid IS NULL OR f.artifact_id = {artifact}::uuid), '{{}}') AS sources \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         CROSS JOIN LATERAL unnest(f.aliases) AS alias WHERE {PLACES_OF}) x \
         LEFT JOIN LATERAL ({decision}) dc ON true \
         LEFT JOIN LATERAL (SELECT k.cve_id AS kev_id, to_char(k.date_added, 'YYYY-MM-DD') AS kev_added, \
         s.version AS kev_version, {retrieved} AS kev_retrieved_us \
         FROM enrichment.kev k JOIN enrichment.snapshots s ON s.id = k.snapshot_id \
         WHERE k.snapshot_id = (SELECT kev FROM snapshot_ids) AND k.cve_id = ANY (x.aliases) \
         ORDER BY k.date_added, k.cve_id LIMIT 1) kv ON true \
         LEFT JOIN LATERAL (SELECT e.value::float8 AS epss_value, e.value::text AS epss_text, \
         e.cve_id AS epss_id, \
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
         ORDER BY {order}"
    )
}
