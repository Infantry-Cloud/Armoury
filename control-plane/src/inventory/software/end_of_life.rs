//! End-of-life data on Software detail (Story 4.9): each package joined at read time to the current
//! endoflife.date snapshot by exact purl, the Packages cell counts, and the source's provenance.

use std::{collections::HashMap, time::Duration};

use armoury_httpapi::models;
use jiff::Timestamp;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{Software, detail::EndOfLife, packages, posture_error, store::Detail};
use crate::{
    enrichment::{
        Check, Feed,
        end_of_life::{Cycle, Status, judge, purl_key, read},
    },
    inventory::Error,
    posture::{caveats, freshness, time},
};

const FEED: &str = "end_of_life";

/// The current snapshot and its cycles under the purl keys of some packages.
pub struct Joined {
    current: Option<read::Current>,
    cycles: HashMap<String, Vec<Cycle>>,
}

/// The Packages cell: the distinct packages past their end of life and with no end-of-life data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub past: i64,
    pub unknown: i64,
}

/// Joins `purls` to the current snapshot; nothing to join without one.
pub async fn join<'a>(
    connection: &mut PgConnection,
    purls: impl Iterator<Item = &'a str>,
) -> Result<Joined, Error> {
    let current = read::current(connection).await?;
    join_to(connection, current, purls).await
}

async fn join_to<'a>(
    connection: &mut PgConnection,
    current: Option<read::Current>,
    purls: impl Iterator<Item = &'a str>,
) -> Result<Joined, Error> {
    let Some(current) = current else {
        return Ok(Joined {
            current: None,
            cycles: HashMap::new(),
        });
    };
    let mut keys: Vec<String> = purls.filter_map(purl_key).collect();
    keys.sort_unstable();
    keys.dedup();
    let cycles = read::cycles(connection, current.id, &keys).await?;
    Ok(Joined {
        current: Some(current),
        cycles,
    })
}

impl Joined {
    fn status(&self, purl: &str, version: &str) -> (Status, Option<&Cycle>) {
        match &self.current {
            Some(current) => judge(
                Some(purl).filter(|purl| !purl.is_empty()),
                version,
                &self.cycles,
                current.today,
            ),
            None => (Status::Unknown, None),
        }
    }

    /// One row of the Packages tab with its end of life.
    pub fn item(&self, row: packages::Package) -> Result<models::ArtifactPackage, Error> {
        let end_of_life = self.package(&row.purl, &row.version)?;
        let mut package =
            models::ArtifactPackage::new(row.name, row.version, row.package_type, end_of_life);
        package.purl = Some(row.purl).filter(|purl| !purl.is_empty());
        Ok(package)
    }

    /// The package's status, its cycle's date and release, and the snapshot it came from.
    fn package(&self, purl: &str, version: &str) -> Result<models::PackageEndOfLife, Error> {
        let (status, cycle) = self.status(purl, version);
        let named = match status {
            Status::Past => "past",
            Status::Supported => "supported",
            Status::Unknown => "unknown",
        };
        let mut shown = models::PackageEndOfLife::new(named.to_owned());
        if let Some(cycle) = cycle {
            shown.date = cycle.eol_from;
            shown.release = Some(format!("{} {}", cycle.product, cycle.cycle));
        }
        if let Some(current) = &self.current {
            shown.version = Some(current.version.clone());
            shown.retrieved_at = Some(time(current.retrieved_us).map_err(posture_error)?);
        }
        Ok(shown)
    }
}

/// The end-of-life part of artifact `id`'s detail: the counts, the source and its freshness entry.
pub async fn detail(
    software: &Software,
    connection: &mut PgConnection,
    id: Uuid,
    found: &Detail,
) -> Result<EndOfLife, Error> {
    let sbom = found.sbom_status.as_deref() == Some("done");
    let (current, counts) = summary(connection, id, sbom).await?;
    // NOTE: air-gapped, a refused bundle import is reported by the bundle entry, so only age counts.
    let check = if software.feeds.air_gapped() {
        Check::default()
    } else {
        software.enrichment.check(Feed::EndOfLife)
    };
    let now = time(found.now_us).map_err(posture_error)?;
    let limit = software.end_of_life_stale_after;
    let (source, freshness) = provenance(current.as_ref(), sbom, &check, now, limit)?;
    Ok(EndOfLife {
        counts,
        source,
        freshness,
    })
}

/// The snapshot, and with a stored SBOM and a snapshot the counts over every distinct package.
async fn summary(
    connection: &mut PgConnection,
    id: Uuid,
    sbom: bool,
) -> Result<(Option<read::Current>, Option<Counts>), Error> {
    let current = read::current(connection).await?;
    if current.is_none() || !sbom {
        return Ok((current, None));
    }
    let packages = packages::all_packages(connection, id).await?;
    let purls = packages.iter().map(|(purl, _)| purl.as_str());
    let joined = join_to(connection, current, purls).await?;
    let mut counts = Counts {
        past: 0,
        unknown: 0,
    };
    for (purl, version) in &packages {
        match joined.status(purl, version).0 {
            Status::Past => counts.past += 1,
            Status::Unknown => counts.unknown += 1,
            Status::Supported => {}
        }
    }
    Ok((joined.current, Some(counts)))
}

/// The source with its version and retrieval (count 1 with a stored SBOM), and its freshness entry
/// with the stale caveat once it has loaded.
fn provenance(
    current: Option<&read::Current>,
    sbom: bool,
    check: &Check,
    now: Timestamp,
    limit: Duration,
) -> Result<(Option<models::ProvenanceSource>, models::FreshnessFeed), Error> {
    let retrieved = current
        .map(|current| time(current.retrieved_us))
        .transpose()
        .map_err(posture_error)?;
    let mut feed = freshness::enrichment(FEED, retrieved, check, now, limit);
    // NOTE: a never-loaded source is stale without a caveat, as posture's `feed_missing` feeds.
    if feed.stale
        && feed.as_of.is_some()
        && let Some(name) = caveats::feed_name(FEED)
    {
        feed.caveat = caveats::stale_caveat(name, feed.as_of, feed.reason.is_some(), now);
    }
    let source = current.map(|current| {
        let mut source = models::ProvenanceSource::new(
            FEED.to_owned(),
            current.version.clone(),
            i64::from(sbom),
        );
        source.at = retrieved;
        source
    });
    Ok((source, feed))
}
