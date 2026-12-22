//! The not-newer rule of an import: each versioned component against the active one (the Grype DB by
//! `built`, KEV, EPSS and end of life by `published`, the CVE List by its final version), and OSV
//! record by record.

use std::path::Path;

use jiff::{Timestamp, civil::Date};

use super::Refusal;
use crate::{
    enrichment::{self, osv, records, store, update::blocking},
    feeds::{
        Feeds, built,
        bundle::manifest::{Component, Manifest, date},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Older,
    Equal,
    Newer,
}

/// Each component's change in manifest order, and the OSV records newer than the stored ones.
pub(super) struct Changes {
    pub each: [Change; 6],
    pub osv: osv::Zip,
}

/// The change of each component; Err when any is older or none is newer (409), or when a CVE List
/// delta does not start at the active version (400).
pub(super) async fn changes(
    feeds: &Feeds,
    manifest: &Manifest,
    extracted: &Path,
) -> Result<Changes, Refusal> {
    let [grype_db, kev, epss, cve_list, osv, end_of_life] = components(manifest)?;
    let active_built = feeds
        .current()
        .map_err(|error| Refusal::Failed(error.to_string()))?
        .and_then(|db| built(&db.version));
    let built = built(&grype_db.version).ok_or_else(|| {
        Refusal::Rejected(format!(
            "grype_db: its version {:?} is not <schema>_<built>",
            grype_db.version
        ))
    })?;
    let pool = &feeds.pool;
    // NOTE: against the current folder; the kept previous DB is older, so a bundle of it is too.
    let grype = match active_built {
        Some(_) => order(built, active_built),
        None => restored(built, newest_recorded(pool).await?),
    };
    let kev = snapshot(pool, enrichment::Feed::Kev, kev).await?;
    let epss = snapshot(pool, enrichment::Feed::Epss, epss).await?;
    let end_of_life = snapshot(pool, enrichment::Feed::EndOfLife, end_of_life).await?;
    let active_cve = records::cve_version(pool).await.map_err(failed)?;
    let cve = cve_change(cve_list, active_cve).map_err(Refusal::Rejected)?;
    let mut each = [grype, kev, epss, cve, Change::Equal, end_of_life];
    // NOTE: an older component refuses the bundle whatever OSV holds, so its zip is not read.
    if any_older(&each) {
        return Err(not_newer(manifest, &each));
    }
    let stored = records::stored_osv(pool).await.map_err(failed)?;
    let file = osv.files.first().map(|file| extracted.join(&file.path));
    let file = file.ok_or_else(|| Refusal::Rejected("osv: it has no file".to_owned()))?;
    let zip = blocking(move || {
        osv::read_zip(&file, |record| {
            let held = stored.get(&record.id);
            goes_forward(
                record.modified.as_microsecond(),
                held.map(|held| held.modified),
            ) || held.is_some_and(|held| held.gains_severity(record))
        })
    })
    .await
    .map_err(|error| Refusal::Rejected(format!("osv: {error}")))?;
    if !zip.digests.is_empty() {
        each[4] = Change::Newer;
    }
    if refused(&each) {
        return Err(not_newer(manifest, &each));
    }
    Ok(Changes { each, osv: zip })
}

/// The not-newer rule: refused when any component is older than the active one, or none is newer.
pub(super) fn refused(each: &[Change; 6]) -> bool {
    any_older(each) || !each.contains(&Change::Newer)
}

/// Any component older than the active one refuses the bundle, checked before the OSV zip is read.
fn any_older(each: &[Change; 6]) -> bool {
    each.contains(&Change::Older)
}

/// The six components, in the order that the manifest rules fix.
pub(super) fn components(manifest: &Manifest) -> Result<[&Component; 6], Refusal> {
    match manifest.components.as_slice() {
        [a, b, c, d, e, f] => Ok([a, b, c, d, e, f]),
        _ => Err(Refusal::Rejected(
            "the manifest does not list six components".to_owned(),
        )),
    }
}

/// KEV, EPSS or end of life by `published`; the active document's checksum is equal.
async fn snapshot(
    pool: &sqlx::PgPool,
    feed: enrichment::Feed,
    component: &Component,
) -> Result<Change, Refusal> {
    let active = store::current(pool, feed).await.map_err(failed)?;
    let Some(active) = active else {
        return Ok(Change::Newer);
    };
    let checksum = component.files.first().map(|file| file.checksum.as_str());
    let published: Timestamp = component.published.parse().map_err(|_| {
        Refusal::Rejected(format!(
            "{}: its published time is not a time",
            component.name
        ))
    })?;
    Ok(document_change(
        (checksum, published.as_microsecond()),
        (&active.checksum, active.published_us),
    ))
}

/// A KEV or EPSS document `(checksum, published)` against the active one: the same checksum is equal.
/// NOTE: as online, another document published at the same time is newer.
pub(super) fn document_change(bundle: (Option<&str>, i64), active: (&str, i64)) -> Change {
    if bundle.0 == Some(active.0) {
        return Change::Equal;
    }
    match bundle.1 < active.1 {
        true => Change::Older,
        false => Change::Newer,
    }
}

/// A record never goes back: only one newer than the stored record (`modified` in µs) is written.
pub(super) fn goes_forward(modified: i64, stored: Option<i64>) -> bool {
    stored.is_none_or(|stored| modified > stored)
}

/// With no DB folder (a Pod restart empties it, DW-86), the newest recorded DB may come back, an
/// older one may not.
pub(super) fn restored(built: Timestamp, newest_recorded: Option<Timestamp>) -> Change {
    match order(built, newest_recorded) {
        Change::Equal => Change::Newer,
        change => change,
    }
}

/// The `built` time of the newest DB that `feeds.grype_databases` records.
async fn newest_recorded(pool: &sqlx::PgPool) -> Result<Option<Timestamp>, Refusal> {
    let newest: Option<String> = sqlx::query_scalar(
        "SELECT version FROM feeds.grype_databases ORDER BY built DESC, version DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .map_err(|error| Refusal::Failed(error.to_string()))?;
    Ok(newest.as_deref().and_then(built))
}

/// The CVE List by its final version; a delta must start at the active version.
pub(super) fn cve_change(component: &Component, active: Option<Date>) -> Result<Change, String> {
    let version = date(&component.version)?;
    let change = order(version, active);
    if change != Change::Newer || component.kind.as_deref() != Some("delta") {
        return Ok(change);
    }
    let base = component.base.as_deref().unwrap_or_default();
    match active {
        Some(active) if date(base)? == active => Ok(change),
        Some(active) => Err(format!(
            "cve_list: the bundle's delta starts at {base}, but the active CVE List version is {active}; \
             import a bundle made without --scope, which carries a baseline"
        )),
        None => Err(format!(
            "cve_list: the bundle's delta starts at {base}, but no CVE List version is active; \
             import a bundle made without --scope, which carries a baseline"
        )),
    }
}

/// `bundle` against `active`; with nothing active, anything is newer.
pub(super) fn order<T: Ord>(bundle: T, active: Option<T>) -> Change {
    match active.map(|active| bundle.cmp(&active)) {
        None | Some(std::cmp::Ordering::Greater) => Change::Newer,
        Some(std::cmp::Ordering::Equal) => Change::Equal,
        Some(std::cmp::Ordering::Less) => Change::Older,
    }
}

fn not_newer(manifest: &Manifest, each: &[Change; 6]) -> Refusal {
    let named = |wanted: Change| -> Vec<String> {
        manifest
            .components
            .iter()
            .zip(each)
            .filter(|(_, change)| **change == wanted)
            .map(|(component, _)| component.name.clone())
            .collect()
    };
    Refusal::NotNewer {
        older: named(Change::Older),
        unchanged: named(Change::Equal),
    }
}

fn failed(error: enrichment::Error) -> Refusal {
    Refusal::Failed(error.to_string())
}
