//! The record upserts: one statement per batch; a record whose content is the stored one keeps its
//! row and snapshot, so only a content change writes a history version.

use sqlx::{Postgres, Transaction};

use crate::enrichment::{Error, cve, osv};

fn to_json<T: serde::Serialize>(value: &T) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|error| Error::Invalid(error.to_string()))
}

/// Upserts the records; a record whose content is the stored one keeps its row and snapshot.
pub(super) async fn upsert_cve(
    transaction: &mut Transaction<'_, Postgres>,
    snapshot: i64,
    records: &[cve::Record],
) -> Result<u64, Error> {
    let ids: Vec<&str> = records
        .iter()
        .map(|record| record.cve_id.as_str())
        .collect();
    let states: Vec<&str> = records.iter().map(|record| record.state.as_str()).collect();
    let assigners: Vec<Option<&str>> = records
        .iter()
        .map(|record| record.assigner.as_deref())
        .collect();
    let updated: Vec<Option<String>> = records
        .iter()
        .map(|record| record.date_updated.map(|at| at.to_string()))
        .collect();
    let descriptions: Vec<Option<&str>> = records
        .iter()
        .map(|record| record.description.as_deref())
        .collect();
    let cvss = records
        .iter()
        .map(|record| to_json(&record.cvss))
        .collect::<Result<Vec<_>, _>>()?;
    let affected = records
        .iter()
        .map(|record| record.affected.as_ref().map(to_json).transpose())
        .collect::<Result<Vec<_>, _>>()?;
    let done = sqlx::query(
        "INSERT INTO enrichment.cve_records AS c \
         (cve_id, snapshot_id, state, assigner, date_updated, description, cvss, affected) \
         SELECT r.cve_id, $1, r.state, r.assigner, r.updated::timestamptz, r.description, \
         r.cvss::jsonb, r.affected::jsonb \
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[]) \
         AS r (cve_id, state, assigner, updated, description, cvss, affected) \
         ON CONFLICT (cve_id) DO UPDATE SET snapshot_id = EXCLUDED.snapshot_id, state = EXCLUDED.state, \
         assigner = EXCLUDED.assigner, date_updated = EXCLUDED.date_updated, \
         description = EXCLUDED.description, cvss = EXCLUDED.cvss, affected = EXCLUDED.affected \
         WHERE (c.state, c.assigner, c.date_updated, c.description, c.cvss, c.affected) \
         IS DISTINCT FROM (EXCLUDED.state, EXCLUDED.assigner, EXCLUDED.date_updated, \
         EXCLUDED.description, EXCLUDED.cvss, EXCLUDED.affected)",
    )
    .bind(snapshot)
    .bind(ids)
    .bind(states)
    .bind(assigners)
    .bind(updated)
    .bind(descriptions)
    .bind(cvss)
    .bind(affected)
    .execute(&mut **transaction)
    .await?;
    Ok(done.rows_affected())
}

pub(super) async fn upsert_osv(
    transaction: &mut Transaction<'_, Postgres>,
    snapshot: i64,
    records: &[osv::Record],
) -> Result<u64, Error> {
    let ids: Vec<&str> = records.iter().map(|record| record.id.as_str()).collect();
    let keys = records
        .iter()
        .map(|record| to_json(&record.keys))
        .collect::<Result<Vec<_>, _>>()?;
    let modified: Vec<String> = records
        .iter()
        .map(|record| record.modified.to_string())
        .collect();
    let withdrawn: Vec<Option<String>> = records
        .iter()
        .map(|record| record.withdrawn.map(|at| at.to_string()))
        .collect();
    let summaries: Vec<Option<&str>> = records
        .iter()
        .map(|record| record.summary.as_deref())
        .collect();
    let details: Vec<Option<&str>> = records
        .iter()
        .map(|record| record.details.as_deref())
        .collect();
    let severity = records
        .iter()
        .map(|record| to_json(&record.severity))
        .collect::<Result<Vec<_>, _>>()?;
    let affected = records
        .iter()
        .map(|record| to_json(&record.affected))
        .collect::<Result<Vec<_>, _>>()?;
    let done = sqlx::query(
        "INSERT INTO enrichment.osv_records AS o \
         (id, snapshot_id, keys, modified, withdrawn, summary, details, severity, affected) \
         SELECT r.id, $1, ARRAY(SELECT jsonb_array_elements_text(r.keys::jsonb)), \
         r.modified::timestamptz, r.withdrawn::timestamptz, r.summary, r.details, r.severity::jsonb, \
         r.affected::jsonb \
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], \
         $8::text[], $9::text[]) AS r (id, keys, modified, withdrawn, summary, details, severity, affected) \
         ON CONFLICT (id) DO UPDATE SET snapshot_id = EXCLUDED.snapshot_id, keys = EXCLUDED.keys, \
         modified = EXCLUDED.modified, withdrawn = EXCLUDED.withdrawn, summary = EXCLUDED.summary, \
         details = EXCLUDED.details, severity = EXCLUDED.severity, affected = EXCLUDED.affected \
         WHERE (o.keys, o.modified, o.withdrawn, o.summary, o.details, o.severity, o.affected) \
         IS DISTINCT FROM (EXCLUDED.keys, EXCLUDED.modified, EXCLUDED.withdrawn, EXCLUDED.summary, \
         EXCLUDED.details, EXCLUDED.severity, EXCLUDED.affected)",
    )
    .bind(snapshot)
    .bind(ids)
    .bind(keys)
    .bind(modified)
    .bind(withdrawn)
    .bind(summaries)
    .bind(details)
    .bind(severity)
    .bind(affected)
    .execute(&mut **transaction)
    .await?;
    Ok(done.rows_affected())
}
