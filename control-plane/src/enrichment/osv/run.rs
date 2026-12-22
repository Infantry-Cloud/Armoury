//! One check of OSV, fleet-scoped or a full mirror: the records whose `modified` differs from the
//! stored one are written as one snapshot; a check with nothing to write only advances the last check.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::File,
    path::Path,
    sync::Arc,
    time::Duration,
};

use jiff::{SignedDuration, Timestamp};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::{ALL_LIMIT, Listed, Record, fleet, query, records};
use crate::{
    enrichment::{
        Enrichment, Error, Feed, OsvMode, SCRATCH_PREFIX, Source,
        records::{self as store, BATCH, Batch, QUEUED, StoredOsv, Written},
        update::{self, Outcome, blocking, retrieved_now},
    },
    tools::RunFolder,
};

/// `all.zip` is about 3.3 GB.
const ALL_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
/// A stored record that joins the fleet is fetched again after this, in case it changed.
const REFETCH_AFTER: SignedDuration = SignedDuration::from_hours(7 * 24);

type Stored = HashMap<String, StoredOsv>;

fn changed(stored: &Stored, record: &Record) -> bool {
    stored.get(&record.id).is_none_or(|held| {
        held.modified != record.modified.as_microsecond() || held.gains_severity(record)
    })
}

/// The record's SHA-256 as stored; a snapshot's checksum is over these in ID order.
fn digest(record: &Record) -> Result<[u8; 32], Error> {
    let json = serde_json::to_vec(record).map_err(|error| Error::Invalid(error.to_string()))?;
    Ok(Sha256::digest(json).into())
}

/// `sha256:` over `<id> <record digest>\n` of each written record, in ID order.
fn checksum<'a>(digests: impl Iterator<Item = (&'a String, &'a [u8; 32])>) -> String {
    let mut hasher = Sha256::new();
    for (id, digest) in digests {
        hasher.update(format!("{id} {}\n", hex::encode(digest)));
    }
    format!("sha256:{}", hex::encode(hasher.finalize()))
}

impl Enrichment {
    pub(in crate::enrichment) async fn update_osv(
        &self,
        source: &Source,
    ) -> Result<Outcome, Error> {
        let stored = store::stored_osv(&self.pool).await?;
        match source.osv.mode {
            OsvMode::Ids | OsvMode::Fleet => self.by_api(source, stored).await,
            OsvMode::Full => self.full(source, stored).await,
        }
    }

    /// In `fleet` mode only, the advisories of the fleet's packages not on the exclusion list.
    async fn package_advisories(&self, source: &Source) -> Result<Vec<Listed>, Error> {
        if source.osv.mode != OsvMode::Fleet {
            return Ok(Vec::new());
        }
        let kept = source
            .osv
            .exclude
            .keep(store::fleet_purls(&self.pool).await?);
        kept.log("the OSV check");
        let purls = kept.purls;
        let queries: BTreeSet<_> = purls.iter().filter_map(|purl| query(purl)).collect();
        let skipped = purls.iter().filter(|purl| query(purl).is_none()).count();
        if skipped > 0 {
            tracing::info!(
                feed = "osv",
                skipped,
                "purls without a version or malformed are not asked"
            );
        }
        fleet::listed(&source.http, &source.osv_api, queries.into_iter().collect()).await
    }

    /// In `fleet` mode the package advisories, then (`ids` too) the uncovered finding aliases, then
    /// the records not fetched for 7 days, by ID only; only a changed `modified` is written.
    async fn by_api(&self, source: &Source, stored: Stored) -> Result<Outcome, Error> {
        let (http, api) = (&source.http, &source.osv_api);
        let listed = self.package_advisories(source).await?;
        let mut fetched: BTreeMap<String, Record> = BTreeMap::new();
        let mut misses = Vec::new();
        let changed_ids: BTreeSet<String> = listed
            .into_iter()
            .filter(|listed| {
                stored.get(&listed.id).is_none_or(|held| {
                    held.modified != listed.modified.as_microsecond() || held.unrated
                })
            })
            .map(|listed| listed.id)
            .collect();
        let (records, missed) = fleet::fetch(http, api, changed_ids.into_iter().collect()).await?;
        keep(&mut fetched, records);
        misses.extend(missed);

        let now = Timestamp::now();
        let known_misses = self.osv_memory(|memory| {
            memory
                .misses
                .retain(|_, at| now.duration_since(*at) <= REFETCH_AFTER);
            memory.misses.clone()
        });
        let covered: HashSet<&String> = fetched.values().flat_map(|record| &record.keys).collect();
        let aliases: Vec<String> = store::uncovered_aliases(&self.pool)
            .await?
            .into_iter()
            .filter(|alias| !covered.contains(alias) && !known_misses.contains_key(alias))
            .collect();
        let (records, missed) = fleet::fetch(http, api, aliases).await?;
        keep(&mut fetched, records);
        misses.extend(missed);

        let last_fetched = self.osv_memory(|memory| memory.fetched.clone());
        let stale: Vec<String> = store::fleet_records(&self.pool)
            .await?
            .into_iter()
            .filter(|(id, retrieved_us)| {
                let last = last_fetched
                    .get(id)
                    .copied()
                    .or_else(|| Timestamp::from_microsecond(*retrieved_us).ok());
                !fetched.contains_key(id)
                    && last.is_none_or(|at| now.duration_since(at) > REFETCH_AFTER)
            })
            .map(|(id, _)| id)
            .collect();
        let (records, missed) = fleet::fetch(http, api, stale).await?;
        keep(&mut fetched, records);
        misses.extend(missed);
        self.osv_memory(|memory| {
            memory
                .misses
                .extend(misses.iter().map(|id| (id.clone(), now)));
        });

        let count = fetched.len();
        let ids: Vec<String> = fetched.keys().cloned().chain(misses).collect();
        let written: Vec<Record> = fetched
            .into_values()
            .filter(|record| changed(&stored, record))
            .collect();
        let outcome = if written.is_empty() {
            Outcome::Unchanged(format!("{count} OSV records fetched, none changed"))
        } else {
            let digests = written
                .iter()
                .map(|record| Ok((record.id.clone(), digest(record)?)))
                .collect::<Result<BTreeMap<_, _>, Error>>()?;
            let newest = written
                .iter()
                .map(|record| record.modified)
                .max()
                .unwrap_or(now);
            let batches = store::ready(written, Batch::Osv);
            self.write(
                api.as_str(),
                source.osv.mode,
                &digests,
                newest,
                retrieved_now(),
                batches,
            )
            .await?
        };
        // Only after the write, so a failed check fetches them again next time.
        self.osv_memory(|memory| memory.fetched.extend(ids.into_iter().map(|id| (id, now))));
        Ok(outcome)
    }

    /// Every record of `all.zip`: validated whole first, then the changed ones streamed in.
    async fn full(&self, source: &Source, stored: Stored) -> Result<Outcome, Error> {
        let folder = RunFolder::create(&source.scratch, SCRATCH_PREFIX)
            .map_err(|error| Error::Download(format!("the scratch folder: {error}")))?;
        let archive = folder.path().join("all.zip");
        update::download_file(
            &source.http,
            &source.osv_all,
            ALL_LIMIT,
            ALL_TIMEOUT,
            &archive,
        )
        .await?;
        let retrieved_at = retrieved_now();
        let path = archive.clone();
        let Zip {
            digests,
            newest,
            read,
        } = blocking(move || read_zip(&path, |record| changed(&stored, record))).await?;
        let Some(newest) = newest else {
            return Ok(Outcome::Unchanged(format!(
                "{read} OSV records read from the mirror, none changed"
            )));
        };
        let wanted: Arc<HashSet<String>> = Arc::new(digests.keys().cloned().collect());
        let (sender, receiver) = mpsc::channel(QUEUED);
        let producer = tokio::task::spawn_blocking(move || stream(&archive, &wanted, &sender));
        let outcome = self
            .write(
                source.osv_all.as_str(),
                OsvMode::Full,
                &digests,
                newest,
                retrieved_at,
                receiver,
            )
            .await;
        let _ = producer.await;
        drop(folder);
        outcome
    }

    async fn write(
        &self,
        url: &str,
        mode: OsvMode,
        digests: &BTreeMap<String, [u8; 32]>,
        newest: Timestamp,
        retrieved_at: Timestamp,
        batches: mpsc::Receiver<Result<Batch, Error>>,
    ) -> Result<Outcome, Error> {
        let snapshot = Snapshot {
            url,
            mode: mode.name(),
            digests,
            newest,
            retrieved_at,
        };
        let mut transaction = self.pool.begin().await?;
        let activated = activate(&mut transaction, &snapshot, batches, None).await?;
        transaction.commit().await?;
        Ok(match activated {
            Some(id) => Outcome::Activated {
                id,
                version: newest.to_string(),
                entries: digests.len(),
            },
            None => Outcome::Unchanged(format!(
                "the OSV snapshot {} is already stored",
                checksum(digests.iter())
            )),
        })
    }
}

/// The OSV records of one snapshot: where they came from, the mode and each written record's digest.
pub(crate) struct Snapshot<'a> {
    pub url: &'a str,
    pub mode: &'a str,
    pub digests: &'a BTreeMap<String, [u8; 32]>,
    pub newest: Timestamp,
    pub retrieved_at: Timestamp,
}

/// Activates the records that `batches` gives as one snapshot, in the caller's transaction (online
/// and the bundle import); None when the same snapshot is already stored. `deferred` as `store::activate`.
pub(crate) async fn activate(
    transaction: &mut sqlx::PgConnection,
    snapshot: &Snapshot<'_>,
    batches: mpsc::Receiver<Result<Batch, Error>>,
    deferred: Option<&mut crate::evidence::Deferred>,
) -> Result<Option<i64>, Error> {
    let version = snapshot.newest.to_string();
    let checksum = checksum(snapshot.digests.iter());
    let written = Written {
        feed: Feed::Osv,
        url: snapshot.url,
        version: &version,
        published: snapshot.newest,
        retrieved_at: snapshot.retrieved_at,
        checksum: &checksum,
        entries: snapshot.digests.len(),
        detail: ("mode", snapshot.mode),
    };
    Ok(store::activate(transaction, &written, batches, deferred)
        .await?
        .map(|(id, _)| id))
}

/// What a validated OSV zip holds: the digest of each record that the reader kept, the newest
/// `modified` among them, and how many records it read.
pub(crate) struct Zip {
    pub digests: BTreeMap<String, [u8; 32]>,
    pub newest: Option<Timestamp>,
    pub read: usize,
}

/// Reads every record of the zip at `path`, each valid and listed once, and keeps those that `wanted`
/// takes (online `full`, `bundle create` and the import).
pub(crate) fn read_zip(path: &Path, wanted: impl Fn(&Record) -> bool) -> Result<Zip, Error> {
    let mut digests = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut newest = None;
    records(open(path)?, |record| {
        if !seen.insert(record.id.clone()) {
            return Err(Error::Invalid(format!("{} is listed twice", record.id)));
        }
        if wanted(&record) {
            newest = newest.max(Some(record.modified));
            digests.insert(record.id.clone(), digest(&record)?);
        }
        Ok(())
    })?;
    Ok(Zip {
        digests,
        newest,
        read: seen.len(),
    })
}

/// Keeps each record once, by its ID (an alias may fetch a record already fetched).
fn keep(fetched: &mut BTreeMap<String, Record>, records: Vec<Record>) {
    for record in records {
        fetched.entry(record.id.clone()).or_insert(record);
    }
}

fn open(path: &Path) -> Result<File, Error> {
    File::open(path)
        .map_err(|error| Error::Invalid(format!("the archive is not readable: {error}")))
}

/// Sends the `wanted` records of `archive` in batches; a failure is sent too, so nothing is written.
pub(crate) fn stream(
    archive: &Path,
    wanted: &HashSet<String>,
    sender: &mpsc::Sender<Result<Batch, Error>>,
) {
    let mut batch: Vec<Record> = Vec::with_capacity(BATCH);
    let closed = || Error::Invalid("the activation stopped".to_owned());
    let sent = open(archive).and_then(|file| {
        records(file, |record| {
            if !wanted.contains(&record.id) {
                return Ok(());
            }
            batch.push(record);
            if batch.len() == BATCH {
                let full = std::mem::replace(&mut batch, Vec::with_capacity(BATCH));
                sender
                    .blocking_send(Ok(Batch::Osv(full)))
                    .map_err(|_| closed())?;
            }
            Ok(())
        })
    });
    let _ = sender.blocking_send(sent.map(|()| Batch::Osv(batch)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_follows_the_id_order_and_each_record() {
        let a = (String::from("A"), [1u8; 32]);
        let b = (String::from("B"), [2u8; 32]);
        let ordered: BTreeMap<_, _> = [b.clone(), a.clone()].into_iter().collect();
        let one = checksum(ordered.iter());
        assert_eq!(one, checksum([(&a.0, &a.1), (&b.0, &b.1)].into_iter()));
        assert_ne!(one, checksum([(&b.0, &b.1), (&a.0, &a.1)].into_iter()));
        assert_ne!(one, checksum([(&a.0, &a.1)].into_iter()));
        assert!(one.starts_with("sha256:") && one.len() == 71);
    }
}
