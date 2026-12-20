//! Settings → Sources (`GET /api/v1/feeds`, Story 4.7): each feed's newest versions from the
//! database, its last success and last failure from this process, and the OSV mode (Story 4.13).

use armoury_httpapi::models::{self, FeedName};
use sqlx::{AssertSqlSafe, PgPool};

use super::{Error, Posture, time};
use crate::{enrichment, feeds::Check};

/// The most versions listed per feed.
pub const VERSIONS: i64 = 10;

/// One stored version of a feed; never its download URL.
#[derive(Debug, sqlx::FromRow)]
struct Version {
    feed: String,
    version: String,
    as_of_us: i64,
}

/// The newest versions of each feed, newest first; the bundle's by manifest digest and creation time.
fn versions() -> String {
    let micros = |column: &str| format!("floor(extract(epoch FROM {column}) * 1000000)::bigint");
    let snapshots = ["kev", "epss", "cve_list", "osv", "end_of_life"].map(|source| {
        format!(
            "(SELECT '{source}' AS feed, version, {} AS as_of_us, \
             row_number() OVER (ORDER BY id DESC) AS rank FROM enrichment.snapshots \
             WHERE source = '{source}' ORDER BY id DESC LIMIT {VERSIONS})",
            micros("retrieved_at")
        )
    });
    format!(
        "(SELECT 'vulnerability_db' AS feed, version, {} AS as_of_us, \
         row_number() OVER (ORDER BY activated_at DESC, version DESC) AS rank \
         FROM feeds.grype_databases ORDER BY activated_at DESC, version DESC LIMIT {VERSIONS}) \
         UNION ALL {} UNION ALL \
         (SELECT 'bundle', manifest_digest, {}, row_number() OVER (ORDER BY id DESC) \
         FROM feeds.bundle_imports ORDER BY id DESC LIMIT {VERSIONS}) \
         ORDER BY feed, rank",
        micros("activated_at"),
        snapshots.join(" UNION ALL "),
        micros("created_at"),
    )
}

impl Posture {
    /// The answer of `GET /api/v1/feeds`, in the strip's order; the bundle only when air-gapped.
    pub async fn feeds(&self) -> Result<models::FeedList, Error> {
        let (now_us, rows) = read(&self.pool).await?;
        let air_gapped = self.feeds.air_gapped();
        let mut order = vec![
            FeedName::VulnerabilityDb,
            FeedName::Kev,
            FeedName::Epss,
            FeedName::CveList,
            FeedName::Osv,
            FeedName::EndOfLife,
        ];
        if air_gapped {
            order.push(FeedName::Bundle);
        }
        let feeds = order
            .into_iter()
            .map(|feed| {
                let versions = rows
                    .iter()
                    .filter(|row| row.feed == feed.to_string())
                    .map(|row| {
                        Ok(models::FeedVersion::new(
                            row.version.clone(),
                            time(row.as_of_us)?,
                        ))
                    })
                    .collect::<Result<_, Error>>()?;
                let mut check = self.check(feed);
                // An import sets only the bundle's success; the feeds' own one drives their freshness age.
                if air_gapped && feed != FeedName::Bundle {
                    check.succeeded_at = self.feeds.bundle_check().succeeded_at;
                }
                Ok(status(feed, versions, &check))
            })
            .collect::<Result<_, Error>>()?;
        let osv_mode = match self.osv_mode {
            enrichment::OsvMode::Ids => models::OsvMode::Ids,
            enrichment::OsvMode::Fleet => models::OsvMode::Fleet,
            enrichment::OsvMode::Full => models::OsvMode::Full,
        };
        Ok(models::FeedList::new(
            time(now_us)?,
            air_gapped,
            osv_mode,
            feeds,
        ))
    }

    /// This process's last update or import of `feed`.
    fn check(&self, feed: FeedName) -> Check {
        let enriched = |source| self.enrichment.check(source);
        match feed {
            FeedName::VulnerabilityDb => self.feeds.check(),
            FeedName::Bundle => self.feeds.bundle_check(),
            FeedName::Kev => enriched(enrichment::Feed::Kev),
            FeedName::Epss => enriched(enrichment::Feed::Epss),
            FeedName::CveList => enriched(enrichment::Feed::CveList),
            FeedName::Osv => enriched(enrichment::Feed::Osv),
            FeedName::EndOfLife => enriched(enrichment::Feed::EndOfLife),
        }
    }
}

fn status(feed: FeedName, versions: Vec<models::FeedVersion>, check: &Check) -> models::FeedStatus {
    let mut status = models::FeedStatus::new(feed, versions);
    status.last_success = check.succeeded_at;
    status.last_failure = check
        .last_failure
        .as_ref()
        .map(|failure| models::FeedFailure::new(failure.at, failure.reason.clone()));
    status
}

/// The server time and every feed's newest versions, in one read-only snapshot.
async fn read(pool: &PgPool) -> Result<(i64, Vec<Version>), Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let now_us: i64 =
        sqlx::query_scalar("SELECT floor(extract(epoch FROM now()) * 1000000)::bigint")
            .fetch_one(&mut *transaction)
            .await?;
    let rows = sqlx::query_as(AssertSqlSafe(versions()))
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok((now_us, rows))
}
