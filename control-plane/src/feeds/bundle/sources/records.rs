//! The record sources of a bundle: the CVE List by the online catch-up rule, and OSV scoped by IDs
//! or the fleet (the scope's records as a zip of `<id>.json`) or as the full mirror's `all.zip`.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::{Cursor, Write},
    time::Duration,
};

use jiff::{Timestamp, civil::Date};

use super::{Stage, component, failed};
use crate::{
    enrichment::{
        self, cve,
        osv::{self, fleet},
        update::{self, blocking},
    },
    feeds::bundle::{
        Error,
        manifest::{Component, File},
        run_folder,
        scope::{Scope, is_id},
    },
};

/// The CVE List baseline asset is about 700 MB.
const BASELINE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// `all.zip` is about 3.3 GB.
const ALL_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);

/// The CVE List by the online catch-up rule: the deltas from `base` to `today`, else a baseline.
pub(in crate::feeds::bundle) async fn cve_list(
    source: &enrichment::Source,
    base: Option<Date>,
    today: Date,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "cve_list";
    let fail = |error: enrichment::Error| failed(name, error);
    let base = match (cve::next(base, today), base) {
        (cve::Step::Baseline, _) | (_, None) => return cve_baseline(source, today, stage).await,
        (_, Some(base)) => base,
    };
    let yesterday = today.yesterday().map_err(|error| failed(name, error))?;
    let mut version = base;
    let mut files = Vec::new();
    while let cve::Step::Delta(day) = cve::next(Some(version), today) {
        let url = cve::delta_url(&source.cve_list, day).map_err(fail)?;
        let bytes = match update::download(&source.http, &url, cve::DELTA_LIMIT).await {
            Err(enrichment::Error::NotPublished(_)) if day == yesterday => break,
            Err(enrichment::Error::NotPublished(path)) => {
                return Err(failed(
                    name,
                    format!("the end-of-day delta of {day} is missing ({path} answered HTTP 404)"),
                ));
            }
            downloaded => downloaded.map_err(fail)?.0,
        };
        let bytes = blocking(move || {
            cve::records(Cursor::new(&bytes), |_| Ok(()))?;
            Ok(bytes)
        })
        .await
        .map_err(fail)?;
        files.push(stage.write(name, &format!("{day}_delta_CVEs_at_end_of_day.zip"), &bytes)?);
        version = day.tomorrow().map_err(|error| failed(name, error))?;
    }
    let published = cve::midnight(version).map_err(fail)?;
    let mut built = component(
        name,
        source.cve_list.as_str(),
        version.to_string(),
        published,
    );
    built.kind = Some("delta".to_owned());
    built.base = Some(base.to_string());
    built.files = files;
    Ok(built)
}

/// Today's midnight baseline, else (404) yesterday's, with every record valid and the minimum count.
async fn cve_baseline(
    source: &enrichment::Source,
    today: Date,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "cve_list";
    let fail = |error: enrichment::Error| failed(name, error);
    let yesterday = today.yesterday().map_err(|error| failed(name, error))?;
    let mut found = None;
    for day in [today, yesterday] {
        let url = cve::baseline_url(&source.cve_list, day).map_err(fail)?;
        let (staged, path) = stage.place(name, &format!("{day}_all_CVEs_at_midnight.zip.zip"))?;
        let downloaded = update::download_file(
            &source.http,
            &url,
            cve::BASELINE_LIMIT,
            BASELINE_TIMEOUT,
            &staged,
        )
        .await;
        match downloaded {
            Ok(checksum) => {
                found = Some((day, url, staged, path, checksum));
                break;
            }
            Err(enrichment::Error::NotPublished(_)) if day == today => {}
            Err(error) => return Err(fail(error)),
        }
    }
    let Some((day, url, staged, path, checksum)) = found else {
        return Err(failed(name, "no baseline was found"));
    };
    let unpack = run_folder(stage.root, ".unpack-").map_err(|reason| failed(name, reason))?;
    let (asset, folder) = (staged.clone(), unpack.path().to_path_buf());
    blocking(move || {
        let inner = cve::unpack_baseline(&asset, &folder)?;
        let file = std::fs::File::open(&inner)
            .map_err(|error| enrichment::Error::Invalid(error.to_string()))?;
        let entries = cve::records(file, |_| Ok(()))?;
        if entries < cve::BASELINE_MINIMUM {
            return Err(enrichment::Error::Invalid(format!(
                "the baseline has {entries} records, fewer than {}",
                cve::BASELINE_MINIMUM
            )));
        }
        Ok(())
    })
    .await
    .map_err(fail)?;
    drop(unpack);
    let size = std::fs::metadata(&staged)
        .map_err(|error| failed(name, error))?
        .len();
    let published = cve::midnight(day).map_err(fail)?;
    let mut built = component(name, url.as_str(), day.to_string(), published);
    built.kind = Some("baseline".to_owned());
    built.files.push(File {
        path,
        size,
        checksum,
    });
    Ok(built)
}

/// OSV in the scope's mode: an `ids` or `fleet` scope's records as a zip of `<id>.json`, else `all.zip`.
pub(in crate::feeds::bundle) async fn osv(
    source: &enrichment::Source,
    scope: Option<&Scope>,
    created_at: Timestamp,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    match scope.filter(|scope| scope.osv_mode != "full") {
        Some(scope) => osv_scoped(source, scope, created_at, stage).await,
        None => osv_full(source, created_at, stage).await,
    }
}

/// The records that querybatch lists for a fleet scope's packages, and each scope ID that OSV has.
async fn osv_scoped(
    source: &enrichment::Source,
    scope: &Scope,
    created_at: Timestamp,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "osv";
    let fail = |error: enrichment::Error| failed(name, error);
    let (http, api) = (&source.http, &source.osv_api);
    let queries = scope
        .packages
        .iter()
        .map(|package| package.query().map_err(|reason| failed(name, reason)))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let fleet_mode = scope.osv_mode == "fleet";
    let listed = if fleet_mode {
        fleet::listed(http, api, queries.into_iter().collect())
            .await
            .map_err(fail)?
    } else {
        Vec::new()
    };
    let mut ids: BTreeSet<String> = scope.vulnerability_ids.iter().cloned().collect();
    ids.extend(listed.into_iter().map(|listed| listed.id));
    if let Some(bad) = ids.iter().find(|id| !is_id(id)) {
        return Err(failed(
            name,
            format!("OSV lists {bad:?}, which is not a safe ID"),
        ));
    }
    let (fetched, _missed) =
        fleet::fetch_raw(http, api, ids.into_iter().collect(), |fetched| fetched)
            .await
            .map_err(fail)?;
    // ponytail: every fleet record and the zip are in memory (about 124 MB RSS at 980 records, bound: the
    // scope's 250,000 IDs); the upgrade writes each record into a zip in the staging folder as it arrives.
    let mut records = BTreeMap::new();
    for (record, bytes) in fetched {
        if !is_id(&record.id) {
            return Err(failed(
                name,
                format!("the record {:?} has no safe ID", record.id),
            ));
        }
        records.entry(record.id).or_insert((record.modified, bytes));
    }
    let newest = records.values().map(|(modified, _)| *modified).max();
    let zip = blocking(move || fleet_zip(&records)).await.map_err(fail)?;
    let mut built = component(
        name,
        api.as_str(),
        newest.unwrap_or(created_at).to_string(),
        newest.unwrap_or(created_at),
    );
    let file = format!("{}.zip", scope.osv_mode);
    built.mode = Some(scope.osv_mode.clone());
    built.files.push(stage.write(name, &file, &zip)?);
    Ok(built)
}

/// A zip of each record as OSV served it, `<id>.json` in ID order (the `all.zip` layout).
fn fleet_zip(
    records: &BTreeMap<String, (Timestamp, Vec<u8>)>,
) -> Result<Vec<u8>, enrichment::Error> {
    let invalid = |error: &dyn std::fmt::Display| enrichment::Error::Invalid(error.to_string());
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (id, (_, bytes)) in records {
        writer
            .start_file(format!("{id}.json"), options)
            .map_err(|error| invalid(&error))?;
        writer.write_all(bytes).map_err(|error| invalid(&error))?;
    }
    Ok(writer
        .finish()
        .map_err(|error| invalid(&error))?
        .into_inner())
}

/// The full mirror's `all.zip` as served, each record valid and listed once.
async fn osv_full(
    source: &enrichment::Source,
    created_at: Timestamp,
    stage: &Stage<'_>,
) -> Result<Component, Error> {
    let name = "osv";
    let fail = |error: enrichment::Error| failed(name, error);
    let (staged, path) = stage.place(name, "all.zip")?;
    let checksum = update::download_file(
        &source.http,
        &source.osv_all,
        osv::ALL_LIMIT,
        ALL_TIMEOUT,
        &staged,
    )
    .await
    .map_err(fail)?;
    let archive = staged.clone();
    let newest = blocking(move || {
        let file = std::fs::File::open(&archive)
            .map_err(|error| enrichment::Error::Invalid(error.to_string()))?;
        let mut seen = HashSet::new();
        let mut newest = None;
        osv::records(file, |record| {
            if !seen.insert(record.id.clone()) {
                return Err(enrichment::Error::Invalid(format!(
                    "{} is listed twice",
                    record.id
                )));
            }
            newest = newest.max(Some(record.modified));
            Ok(())
        })?;
        Ok(newest)
    })
    .await
    .map_err(fail)?;
    let size = std::fs::metadata(&staged)
        .map_err(|error| failed(name, error))?
        .len();
    let version = newest.unwrap_or(created_at);
    let mut built = component(name, source.osv_all.as_str(), version.to_string(), version);
    built.mode = Some("full".to_owned());
    built.files.push(File {
        path,
        size,
        checksum,
    });
    Ok(built)
}
