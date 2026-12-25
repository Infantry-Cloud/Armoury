//! What a ledger entry is about: the kind of its subject and the subject's name in words.

use std::collections::HashMap;

use armoury_httpapi::models::AuditSubjectKind;
use sqlx::{AssertSqlSafe, PgConnection};
use uuid::Uuid;

use super::store::Row;
use crate::inventory;

/// The part of a subject before its first colon, and the kind it stands for.
const KINDS: [(&str, AuditSubjectKind); 11] = [
    ("artifact", AuditSubjectKind::Software),
    ("finding", AuditSubjectKind::Finding),
    ("connection", AuditSubjectKind::Connection),
    ("cluster", AuditSubjectKind::Cluster),
    ("grype_db", AuditSubjectKind::VulnerabilityData),
    ("enrichment_snapshot", AuditSubjectKind::VulnerabilityData),
    ("feed_bundle", AuditSubjectKind::VulnerabilityData),
    ("vex_document", AuditSubjectKind::VendorVex),
    ("signature-policy", AuditSubjectKind::SignaturePolicy),
    ("checkpoint", AuditSubjectKind::AuditTrail),
    ("key", AuditSubjectKind::AuditTrail),
];

fn split(subject: &str) -> (&str, &str) {
    subject.split_once(':').unwrap_or((subject, ""))
}

pub fn kind(subject: &str) -> AuditSubjectKind {
    let (prefix, _) = split(subject);
    KINDS
        .iter()
        .find(|(known, _)| *known == prefix)
        .map_or(AuditSubjectKind::Other, |(_, kind)| *kind)
}

/// The prefixes that a subject of `kind` has (true), or for `other` all those it does not have (false).
pub fn prefixes(kind: AuditSubjectKind) -> (bool, Vec<&'static str>) {
    let other = kind == AuditSubjectKind::Other;
    let prefixes = KINDS
        .iter()
        .filter(|(_, known)| other || *known == kind)
        .map(|(prefix, _)| *prefix)
        .collect();
    (!other, prefixes)
}

/// The names that the software and the clusters of a page have now, by ID.
#[derive(Default)]
pub struct Known(HashMap<Uuid, String>);

/// The ID of a subject of this kind; None for one that is no UUID, which SQL must never cast.
fn id_of(subject: &str, wanted: &str) -> Option<Uuid> {
    let (prefix, id) = split(subject);
    (prefix == wanted)
        .then(|| Uuid::parse_str(id).ok())
        .flatten()
}

pub async fn known(connection: &mut PgConnection, rows: &[&Row]) -> sqlx::Result<Known> {
    let ids = |wanted: &str| -> Vec<Uuid> {
        rows.iter()
            .filter_map(|row| id_of(&row.subject, wanted))
            .collect()
    };
    let named: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT a.id, a.repository || ' ' || {} FROM inventory.artifacts a WHERE a.id = ANY ($1) \
         UNION ALL SELECT id, name FROM agentgw.clusters WHERE id = ANY ($2)",
        inventory::SOFTWARE_VERSION
    )))
    .bind(ids("artifact"))
    .bind(ids("cluster"))
    .fetch_all(connection)
    .await?;
    Ok(Known(named.into_iter().collect()))
}

/// `name` and its version, when it has one.
fn versioned(name: &str, version: Option<&String>) -> String {
    version.map_or_else(|| name.to_owned(), |version| format!("{name} {version}"))
}

/// The subject in words: its name now, else the one in the entry's content; None leaves its ID.
pub fn name(row: &Row, known: &Known) -> Option<String> {
    let (prefix, rest) = split(&row.subject);
    let current = || known.0.get(&id_of(&row.subject, prefix)?).cloned();
    let recorded = |name: &Option<String>| {
        name.as_ref()
            .map(|name| versioned(name, row.version.as_ref()))
    };
    let name = match prefix {
        "artifact" => current().or_else(|| recorded(&row.repository)),
        "cluster" => current().or_else(|| row.name.clone()),
        "connection" => row.url.clone(),
        "vex_document" => row.vendor.clone(),
        "finding" => row.package_name.as_ref().map(|name| {
            let package = versioned(name, row.package_version.as_ref());
            match &row.vulnerability_id {
                Some(id) => format!("{package} · {id}"),
                None => package,
            }
        }),
        "enrichment_snapshot" => row.version.clone(),
        "grype_db" | "feed_bundle" | "checkpoint" | "key" => Some(rest.to_owned()),
        _ => None,
    };
    name.filter(|name| !name.is_empty())
}
