//! The CVE List of an import: a baseline, or each delta file as its own version in order, validated
//! by the online reader and activated as the online check activates each document.

use std::{
    io::Cursor,
    path::{Path, PathBuf},
};

use jiff::civil::Date;
use tokio::sync::mpsc;

use super::{
    Refusal,
    activate::{Source, read, rejected, source, written_some},
};
use crate::{
    enrichment::{
        self, Feed, cve,
        records::{self, Batch, QUEUED, Written},
        update::blocking,
    },
    evidence,
    feeds::bundle::manifest,
};

/// One CVE List document: a baseline's unpacked `cves.zip`, or a delta's records, with its version.
pub(super) enum CveDocument {
    Baseline {
        inner: PathBuf,
        entries: usize,
        version: Date,
        source: Source,
    },
    Delta {
        records: Vec<cve::Record>,
        version: Date,
        source: Source,
    },
}

/// The baseline, or each delta file as its own version (the day after the file's day), validated.
pub(super) async fn documents(
    component: &manifest::Component,
    extracted: &Path,
) -> Result<Vec<CveDocument>, Refusal> {
    let mut documents = Vec::new();
    let fail = |error: enrichment::Error| rejected("cve_list", error);
    if component.kind.as_deref() == Some("baseline") {
        let file = component
            .files
            .first()
            .ok_or_else(|| rejected("cve_list", "it has no file"))?;
        let (asset, folder) = (extracted.join(&file.path), extracted.join("cve-baseline"));
        std::fs::create_dir_all(&folder).map_err(|error| Refusal::Failed(error.to_string()))?;
        let (inner, entries) = blocking(move || cve::read_baseline(&asset, &folder))
            .await
            .map_err(fail)?;
        documents.push(CveDocument::Baseline {
            inner,
            entries,
            version: manifest::date(&component.version).map_err(|e| rejected("cve_list", e))?,
            source: source(component, 0)?,
        });
        return Ok(documents);
    }
    let mut day = manifest::date(component.base.as_deref().unwrap_or_default())
        .map_err(|error| rejected("cve_list", error))?;
    for (index, file) in component.files.iter().enumerate() {
        let name = file.path.rsplit('/').next().unwrap_or_default();
        if name != format!("{day}_delta_CVEs_at_end_of_day.zip") {
            return Err(rejected(
                "cve_list",
                format!("{name} is not the delta of {day}"),
            ));
        }
        let bytes = read(&extracted.join(&file.path))?;
        let records = blocking(move || cve::read_delta(Cursor::new(bytes)))
            .await
            .map_err(fail)?;
        day = day
            .tomorrow()
            .map_err(|error| rejected("cve_list", error))?;
        documents.push(CveDocument::Delta {
            records,
            version: day,
            source: source(component, index)?,
        });
    }
    if day.to_string() != component.version {
        return Err(rejected(
            "cve_list",
            format!("its deltas end at {day}, not {}", component.version),
        ));
    }
    Ok(documents)
}

/// One CVE List document as its online check activates it, its entry held in `deferred`; true when
/// it was written.
pub(super) async fn apply(
    transaction: &mut sqlx::PgConnection,
    document: CveDocument,
    deferred: &mut evidence::Deferred,
) -> Result<bool, Refusal> {
    let (version, source, entries, kind) = match &document {
        CveDocument::Baseline {
            version,
            source,
            entries,
            ..
        } => (*version, source, *entries, "baseline"),
        CveDocument::Delta {
            version,
            source,
            records,
        } => (*version, source, records.len(), "delta"),
    };
    let (text, url, checksum, retrieved_at) = (
        version.to_string(),
        source.url.clone(),
        source.checksum.clone(),
        source.retrieved_at,
    );
    let written = Written {
        feed: Feed::CveList,
        url: &url,
        version: &text,
        published: cve::midnight(version).map_err(|error| rejected("cve_list", error))?,
        retrieved_at,
        checksum: &checksum,
        entries,
        detail: ("kind", kind),
    };
    let activated = match document {
        CveDocument::Baseline { inner, .. } => {
            let (sender, receiver) = mpsc::channel(QUEUED);
            let producer = tokio::task::spawn_blocking(move || cve::stream(&inner, &sender));
            let activated =
                records::activate(transaction, &written, receiver, Some(deferred)).await;
            let _ = producer.await;
            activated
        }
        CveDocument::Delta {
            records: parsed, ..
        } => {
            let batches = records::ready(parsed, Batch::Cve);
            records::activate(transaction, &written, batches, Some(deferred)).await
        }
    };
    written_some(activated)
}
