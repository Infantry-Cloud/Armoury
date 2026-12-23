//! The issue order (ARCH29, architecture.md "Issue order") as SQL: the one definition that the list,
//! its cursor and an issue's position read. No imports: `tests/issue_order.rs` includes this file.

/// The severity of finding `f` as its rank: 1 critical to 6 not rated.
pub const SEVERITY_RANK: &str = "CASE f.severity WHEN 'critical' THEN 1 WHEN 'high' THEN 2 \
     WHEN 'medium' THEN 3 WHEN 'low' THEN 4 WHEN 'negligible' THEN 5 ELSE 6 END";

/// Adds the sort columns to the relation `issues`, none NULL: `rank` 0 is Licences, `lead_rank` 0 sorts
/// first in its group, and `epss_rank` is the negated value, or 1 without one, so missing is never 0.
pub fn ranked(issues: &str) -> String {
    format!(
        "SELECT i.*, (CASE WHEN i.kind IN ('license_violation', 'license_warning') THEN 0 \
         ELSE coalesce(i.severity_rank, 6) END)::int4 AS rank, \
         (CASE WHEN i.kind = 'license_violation' OR (i.kind = 'vulnerability' AND i.kev) THEN 0 \
         ELSE 1 END)::int4 AS lead_rank, \
         CASE WHEN i.kind = 'vulnerability' THEN coalesce(-i.epss, 1) ELSE 1 END AS epss_rank \
         FROM {issues} i"
    )
}

/// The `ORDER BY` list of the ranked relation `alias`: a total order, as the four texts identify an
/// issue; byte by byte, so the locale of the database never changes it.
pub fn order_by(alias: &str) -> String {
    format!(
        "{alias}.rank, {alias}.lead_rank, {alias}.epss_rank, -{alias}.places, \
         {alias}.vulnerability_id COLLATE \"C\", {alias}.package_name COLLATE \"C\", \
         {alias}.package_version COLLATE \"C\", {alias}.package_type COLLATE \"C\""
    )
}

/// Whether `alias` sorts after the key in the eight placeholders from `first`, in the order of
/// `order_by`; the EPSS rank is bound as text, so it stays the exact decimal.
pub fn after(alias: &str, first: usize) -> String {
    let [rank, lead, epss, places, id, name, version, package_type] =
        std::array::from_fn(|index| first + index);
    format!(
        "({}) > (${rank}::int4, ${lead}::int4, ${epss}::text::numeric, -${places}::int8, \
         ${id}::text, ${name}::text, ${version}::text, ${package_type}::text)",
        order_by(alias)
    )
}

/// Whether `alias` is in the group of `issue` and sorts at or before it: the count is its position.
pub fn at_or_before(alias: &str, issue: &str) -> String {
    format!(
        "{alias}.rank = {issue}.rank AND ({}) <= ({})",
        order_by(alias),
        order_by(issue)
    )
}
