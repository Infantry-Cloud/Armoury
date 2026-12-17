//! One check of the CVE List: a baseline when there is no version or it is over 30 days old, then each
//! published end-of-day delta up to today; each document is one snapshot, applied in order.

use std::{
    fs::File,
    io::{Cursor, Read, Seek},
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::{Timestamp, civil::Date, tz::Offset};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::{
    BASELINE_LIMIT, BASELINE_MINIMUM, DELTA_LIMIT, Record, Step, baseline_url, delta_url, midnight,
    next, records, unpack_baseline,
};
use crate::{
    enrichment::{
        Enrichment, Error, Feed, SCRATCH_PREFIX, Source,
        records::{self as store, BATCH, Batch, QUEUED, Written},
        update::{self, Outcome, blocking, retrieved_now},
    },
    tools::RunFolder,
};

/// The baseline asset is about 700 MB.
const BASELINE_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// One applied document.
struct Applied {
    id: i64,
    version: Date,
    entries: usize,
}

impl Enrichment {
    /// Brings the CVE List to today; only yesterday's delta can be not published yet (404: a success).
    pub(in crate::enrichment) async fn update_cve_list(
        &self,
        source: &Source,
    ) -> Result<Outcome, Error> {
        let today = Offset::UTC.to_datetime(Timestamp::now()).date();
        let yesterday = today
            .yesterday()
            .map_err(|error| Error::Invalid(error.to_string()))?;
        let mut current = store::cve_version(&self.pool).await?;
        let mut last = None;
        loop {
            let (applied, kind) = match next(current, today) {
                Step::Current => break,
                Step::Baseline => (self.baseline(source, today).await?, "baseline"),
                Step::Delta(day) => match self.delta(source, day).await {
                    Err(Error::NotPublished(_)) if day == yesterday => break,
                    // A missing older delta stalls the version: stale until the 30-day rule takes a baseline.
                    Err(Error::NotPublished(path)) => {
                        return Err(Error::Download(format!(
                            "the end-of-day delta of {day} is missing ({path} answered HTTP 404)"
                        )));
                    }
                    applied => (applied?, "delta"),
                },
            };
            // Already stored: the version did not advance, so stop rather than ask again.
            let Some(applied) = applied else { break };
            tracing::info!(
                feed = "cve_list",
                id = applied.id,
                version = %applied.version,
                entries = applied.entries,
                kind,
                "CVE List snapshot activated"
            );
            current = Some(applied.version);
            last = Some(Outcome::Activated {
                id: applied.id,
                version: applied.version.to_string(),
                entries: applied.entries,
            });
        }
        Ok(last.unwrap_or_else(|| {
            Outcome::Unchanged(current.map_or_else(String::new, |day| format!("version {day}")))
        }))
    }

    /// Today's baseline, else (404) yesterday's: downloaded, validated whole, then streamed in.
    async fn baseline(&self, source: &Source, today: Date) -> Result<Option<Applied>, Error> {
        let folder = RunFolder::create(&source.scratch, SCRATCH_PREFIX)
            .map_err(|error| Error::Download(format!("the scratch folder: {error}")))?;
        let asset = folder.path().join("baseline.zip");
        let yesterday = today
            .yesterday()
            .map_err(|error| Error::Invalid(error.to_string()))?;
        let mut found = None;
        for day in [today, yesterday] {
            let url = baseline_url(&source.cve_list, day)?;
            match update::download_file(
                &source.http,
                &url,
                BASELINE_LIMIT,
                BASELINE_TIMEOUT,
                &asset,
            )
            .await
            {
                Ok(checksum) => {
                    found = Some((day, url, checksum));
                    break;
                }
                Err(Error::NotPublished(_)) if day == today => {}
                Err(error) => return Err(error),
            }
        }
        let Some((day, url, checksum)) = found else {
            return Err(Error::Invalid("no baseline was found".to_owned()));
        };
        let retrieved_at = retrieved_now();
        let (inner, entries) =
            blocking(move || read_baseline(&asset, asset.parent().unwrap_or(Path::new("."))))
                .await?;
        let (sender, receiver) = mpsc::channel(QUEUED);
        let producer = tokio::task::spawn_blocking(move || stream(&inner, &sender));
        let version = day.to_string();
        let written = Written {
            feed: Feed::CveList,
            url: url.as_str(),
            version: &version,
            published: midnight(day)?,
            retrieved_at,
            checksum: &checksum,
            entries,
            detail: ("kind", "baseline"),
        };
        let activated = self.activate(&written, receiver).await;
        // The producer stops when the activation drops its end; its own failure reached the activation.
        let _ = producer.await;
        drop(folder);
        Ok(activated?.map(|(id, _)| Applied {
            id,
            version: day,
            entries,
        }))
    }

    /// The end-of-day delta of `day`, which gives the version of the next day.
    async fn delta(&self, source: &Source, day: Date) -> Result<Option<Applied>, Error> {
        let url = delta_url(&source.cve_list, day)?;
        let (bytes, _) = update::download(&source.http, &url, DELTA_LIMIT).await?;
        let retrieved_at = retrieved_now();
        let checksum = format!("sha256:{}", hex::encode(Sha256::digest(&bytes)));
        let parsed = blocking(move || read_delta(Cursor::new(bytes))).await?;
        let version = day
            .tomorrow()
            .map_err(|error| Error::Invalid(error.to_string()))?;
        let entries = parsed.len();
        let version_text = version.to_string();
        let written = Written {
            feed: Feed::CveList,
            url: url.as_str(),
            version: &version_text,
            published: midnight(version)?,
            retrieved_at,
            checksum: &checksum,
            entries,
            detail: ("kind", "delta"),
        };
        let batches = store::ready(parsed, Batch::Cve);
        let activated = self.activate(&written, batches).await?;
        Ok(activated.map(|(id, _)| Applied {
            id,
            version,
            entries,
        }))
    }
}

impl Enrichment {
    /// One CVE List document in its own transaction.
    async fn activate(
        &self,
        written: &Written<'_>,
        batches: mpsc::Receiver<Result<Batch, Error>>,
    ) -> Result<Option<(i64, u64)>, Error> {
        let mut transaction = self.pool.begin().await?;
        let activated = store::activate(&mut transaction, written, batches, None).await?;
        transaction.commit().await?;
        Ok(activated)
    }
}

/// The baseline asset's `cves.zip`, unpacked into `folder`, with every record valid and at least the
/// minimum count; gives its path and its record count (online, `bundle create` and the import).
pub(crate) fn read_baseline(asset: &Path, folder: &Path) -> Result<(PathBuf, usize), Error> {
    let inner = unpack_baseline(asset, folder)?;
    let entries = records(open(&inner)?, |_| Ok(()))?;
    if entries < BASELINE_MINIMUM {
        return Err(Error::Invalid(format!(
            "the baseline has {entries} records, fewer than {BASELINE_MINIMUM}"
        )));
    }
    Ok((inner, entries))
}

/// Every record of an end-of-day delta zip, validated (online, `bundle create` and the import).
pub(crate) fn read_delta<R: Read + Seek>(zip: R) -> Result<Vec<Record>, Error> {
    let mut parsed = Vec::new();
    records(zip, |record| {
        parsed.push(record);
        Ok(())
    })?;
    Ok(parsed)
}

fn open(path: &Path) -> Result<File, Error> {
    File::open(path)
        .map_err(|error| Error::Invalid(format!("the archive is not readable: {error}")))
}

/// Sends the records of `inner` in batches; a failure is sent too, so nothing is written.
pub(crate) fn stream(inner: &Path, sender: &mpsc::Sender<Result<Batch, Error>>) {
    let mut batch: Vec<Record> = Vec::with_capacity(BATCH);
    let closed = || Error::Invalid("the activation stopped".to_owned());
    let sent = open(inner).and_then(|file| {
        records(file, |record| {
            batch.push(record);
            if batch.len() == BATCH {
                let full = std::mem::replace(&mut batch, Vec::with_capacity(BATCH));
                sender
                    .blocking_send(Ok(Batch::Cve(full)))
                    .map_err(|_| closed())?;
            }
            Ok(())
        })
    });
    let last = sent.map(|_| Batch::Cve(batch));
    let _ = sender.blocking_send(last);
}
