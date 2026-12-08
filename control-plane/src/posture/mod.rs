//! Posture capability: the read-only Home summary — fleet counts, checking, coverage gaps, provenance and issues.

mod api;
pub(crate) mod freshness;
mod issues;
mod store;
pub(crate) mod trend;

pub use issues::Issues;
pub(crate) use store::SCOPE;

use std::time::Duration;

use armoury_httpapi::models::{self, GapKind};
use jiff::Timestamp;
use sqlx::PgPool;

use crate::feeds;

use store::{Facts, GapPart};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("posture store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("the feeds folder: {0}")]
    Feeds(#[from] feeds::Error),
    #[error("a stored time {0} is out of range")]
    Time(i64),
    #[error("an issue rank {0} has no group")]
    Rank(i32),
    #[error("a review status: {0}")]
    Status(String),
}

/// The gap kinds that come from artifact states, in answer order; `unreachable` follows them.
const STATE_GAPS: [(&str, GapKind); 4] = [
    ("waiting", GapKind::Waiting),
    ("failed", GapKind::Failed),
    ("unsupported", GapKind::Unsupported),
    ("no_database", GapKind::NoDatabase),
];

#[derive(Clone, Debug)]
pub struct Posture {
    pool: PgPool,
    feeds: feeds::Feeds,
    /// The re-enumeration interval; the package index is stale after 4 of them.
    reenumerate: Duration,
}

impl Posture {
    pub fn new(pool: PgPool, feeds: feeds::Feeds, reenumerate: Duration) -> Self {
        Self {
            pool,
            feeds,
            reenumerate,
        }
    }

    /// The answer of `GET /api/v1/posture`, as of the database's `now()`.
    pub async fn answer(&self) -> Result<models::Posture, Error> {
        let current = self.feeds.current()?;
        let version = current.as_ref().map(|database| database.version.as_str());
        let facts = store::read(&self.pool, version).await?;
        let built = version.and_then(feeds::built);
        answer(&facts, version, built, &self.feeds, self.reenumerate)
    }
}

pub(crate) fn time(microseconds: i64) -> Result<Timestamp, Error> {
    Timestamp::from_microsecond(microseconds).map_err(|_| Error::Time(microseconds))
}

pub(crate) fn optional_time(microseconds: Option<i64>) -> Result<Option<Timestamp>, Error> {
    microseconds.map(time).transpose()
}

fn answer(
    facts: &Facts,
    current_db: Option<&str>,
    built: Option<Timestamp>,
    feeds: &feeds::Feeds,
    reenumerate: Duration,
) -> Result<models::Posture, Error> {
    let counts = &facts.counts;
    let now = time(counts.now_us)?;
    // NOTE: a connected scan snoozes up to 1 h after the DB download, so with a DB it is waiting.
    let (no_database, waiting) = match current_db {
        Some(_) => (0, counts.waiting + counts.no_database),
        None => (counts.no_database, counts.waiting),
    };
    let coverage = models::Coverage::new(
        counts.in_scope,
        counts.sbomd,
        counts.scanned,
        counts.failed,
        counts.unsupported,
        no_database,
        waiting,
    );
    let freshness = vec![
        freshness::vulnerability_db(built, now, feeds.air_gapped()),
        freshness::sbom_index(optional_time(counts.oldest_success_us)?, now, reenumerate),
    ];
    let gaps = gaps(facts, current_db.is_some())?;
    let sources = sources(facts, current_db)?;
    let caveats = caveats(
        &coverage,
        &gaps,
        &freshness,
        &sources,
        feeds.missing_reason(),
    );
    let provenance = models::Provenance::new(sources, coverage, freshness, caveats);
    let mut checking = models::Checking::new(waiting > 0);
    checking.estimate_seconds = facts
        .estimate_seconds
        .filter(|seconds| checking.active && *seconds > 0.0)
        .map(|seconds| seconds.round() as i64);
    let trend = facts
        .trend
        .iter()
        .map(|point| Ok(models::TrendPoint::new(time(point.at_us)?, point.open)))
        .collect::<Result<_, Error>>()?;
    let mut posture =
        models::Posture::new(now, counts.connections, checking, gaps, trend, provenance);
    posture.last_checked_at = optional_time(counts.last_checked_us)?;
    Ok(posture)
}

/// One gap per state with a count, naming the connection with most of it; one per failing connection.
fn gaps(facts: &Facts, db_present: bool) -> Result<Vec<models::PostureGap>, Error> {
    let mut gaps = Vec::new();
    for (state, kind) in STATE_GAPS {
        let mut parts: Vec<GapPart> = Vec::new();
        for part in facts
            .gaps
            .iter()
            .filter(|part| gap_state(&part.state, db_present) == state)
        {
            match parts
                .iter_mut()
                .find(|merged| merged.connection_id == part.connection_id)
            {
                Some(merged) => merged.count += part.count,
                None => parts.push(part.clone()),
            }
        }
        let count: i64 = parts.iter().map(|part| part.count).sum();
        if count == 0 {
            continue;
        }
        let mut gap = models::PostureGap::new(kind, count);
        let top = parts.iter().max_by(|left, right| {
            left.count
                .cmp(&right.count)
                .then(right.url.cmp(&left.url))
                .then(right.connection_id.cmp(&left.connection_id))
        });
        gap.source = top
            .map(|part| models::GapSource::new(part.connection_id, part.url.clone(), part.count));
        if kind == GapKind::Unsupported {
            gap.media_types = Some(facts.media_types.clone());
        }
        gaps.push(gap);
    }
    for failing in &facts.failing {
        let mut gap = models::PostureGap::new(GapKind::Unreachable, failing.count);
        gap.source = Some(models::GapSource::new(
            failing.connection_id,
            failing.url.clone(),
            failing.count,
        ));
        gap.since = optional_time(failing.since_us)?;
        gaps.push(gap);
    }
    Ok(gaps)
}

/// The gap an artifact state joins: with a current DB, a `no_database` scan is only waiting its snooze.
pub(crate) fn gap_state(state: &str, db_present: bool) -> &str {
    match state {
        "no_database" if db_present => "waiting",
        state => state,
    }
}

/// Each tool and DB version among the checked artifacts; the current DB is marked, and listed when unused.
fn sources(
    facts: &Facts,
    current_db: Option<&str>,
) -> Result<Vec<models::ProvenanceSource>, Error> {
    let mut sources = Vec::new();
    for version in &facts.versions {
        let mut source = models::ProvenanceSource::new(
            version.name.clone(),
            version.version.clone(),
            version.count,
        );
        source.at = optional_time(version.at_us)?;
        if version.name == "grype_db" {
            source.current = Some(current_db == Some(version.version.as_str()));
        }
        sources.push(source);
    }
    let listed = |version: &str| {
        sources
            .iter()
            .any(|source| source.name == "grype_db" && source.version == version)
    };
    if let Some(version) = current_db.filter(|version| !listed(version)) {
        let mut source =
            models::ProvenanceSource::new("grype_db".to_owned(), version.to_owned(), 0);
        source.at = optional_time(facts.current_db_at_us)?;
        source.current = Some(true);
        sources.push(source);
    }
    Ok(sources)
}

/// Plain technical sentences for every part the answer does not cover; none when it is complete.
fn caveats(
    coverage: &models::Coverage,
    gaps: &[models::PostureGap],
    freshness: &[models::FreshnessFeed],
    sources: &[models::ProvenanceSource],
    missing_db: &str,
) -> Vec<String> {
    let mut caveats = Vec::new();
    for gap in gaps {
        let count = gap.count;
        let url = gap.source.as_ref().map_or("", |source| source.url.as_str());
        caveats.push(match gap.kind {
            GapKind::Waiting => format!(
                "{count} of {} artifacts in scope are not scanned yet.",
                coverage.in_scope
            ),
            GapKind::Failed => format!("{count} artifacts have a failed SBOM or scan."),
            GapKind::Unsupported => {
                format!("{count} artifacts are of a type that Syft cannot catalogue.")
            }
            GapKind::NoDatabase => {
                format!("{count} artifacts are not scanned: {missing_db}.")
            }
            GapKind::Unreachable => format!(
                "The connection {url} is failing; its {count} artifacts are as of its last enumeration."
            ),
        });
    }
    for feed in freshness.iter().filter(|feed| feed.stale) {
        caveats.push(match (feed.feed.as_str(), feed.as_of) {
            ("vulnerability_db", None) => {
                format!("No vulnerability database is present: {missing_db}.")
            }
            ("vulnerability_db", Some(built)) => {
                format!(
                    "The vulnerability database was built at {built}, past its freshness threshold."
                )
            }
            (_, as_of) => format!(
                "The oldest enumeration finished at {}, more than {} re-enumeration intervals ago.",
                as_of.map_or_else(String::new, |at| at.to_string()),
                freshness::SBOM_INDEX_INTERVALS
            ),
        });
    }
    let older: i64 = sources
        .iter()
        .filter(|source| source.name == "grype_db" && source.current == Some(false))
        .map(|source| source.count)
        .sum();
    let current_present = sources.iter().any(|source| source.current == Some(true));
    if current_present && older > 0 {
        caveats.push(format!(
            "{older} artifacts were scanned with an older vulnerability database than the current one."
        ));
    }
    caveats
}

#[cfg(test)]
mod tests;
