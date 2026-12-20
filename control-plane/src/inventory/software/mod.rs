//! Software (Story 2.11): the read-only list and detail of the artifacts in scope, their packages
//! and audit trail, and the Check again and Try again writes; where each runs (Story 3.5); each
//! package's end of life (Story 4.9); its signature result (Story 4.10).

mod api;
mod check;
pub(crate) mod deployment;
mod detail;
mod end_of_life;
mod row;
mod signature;
mod store;
mod trail;

use std::time::Duration;

use armoury_httpapi::models;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Serialize, de::DeserializeOwned};
use sqlx::PgPool;
use uuid::Uuid;

use super::Error;
use crate::{
    agentgw,
    enrichment::Enrichment,
    feeds,
    posture::{freshness, optional_time, time, trend},
};
pub use check::Requester;
use row::{item, jobs_of};
use store::{After, Job};
use trail::{EntryAfter, PackageAfter};

/// The read model of Software; `main.rs` builds it with the shared pool and queue.
#[derive(Clone, Debug)]
pub struct Software {
    pool: PgPool,
    queue: riverqueue::Client,
    feeds: feeds::Feeds,
    /// The end-of-life source's last check in this process.
    enrichment: Enrichment,
    /// The re-enumeration interval; the package index is stale after 4 of them (as posture).
    reenumerate: Duration,
    /// A cluster's copies read "as of" its last heartbeat from this age (`agentPort.staleAfter`).
    stale_after: Duration,
    /// The vulnerability data is stale after this (posture's threshold, Story 4.7).
    db_stale_after: Duration,
    end_of_life_stale_after: Duration,
}

/// A read that the caller can refuse: a cursor this list did not give, or an artifact outside scope.
pub enum Read<T> {
    Found(T),
    BadCursor,
    NotFound,
}

impl Software {
    pub fn new(
        pool: PgPool,
        queue: riverqueue::Client,
        feeds: feeds::Feeds,
        enrichment: Enrichment,
        reenumerate: Duration,
        agents: &agentgw::Config,
        thresholds: &freshness::Thresholds,
    ) -> Self {
        let db_stale_after = thresholds.limit("vulnerability_db", feeds.air_gapped());
        let end_of_life_stale_after = thresholds.limit("end_of_life", feeds.air_gapped());
        Self {
            pool,
            queue,
            feeds,
            enrichment,
            reenumerate,
            stale_after: agents.stale_after,
            db_stale_after,
            end_of_life_stale_after,
        }
    }

    /// Reads in one repeatable-read, read-only transaction, so the parts of an answer agree.
    async fn snapshot(&self) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, Error> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await?;
        Ok(transaction)
    }

    fn db_present(&self) -> Result<bool, Error> {
        Ok(self.feeds.current().map_err(posture_error)?.is_some())
    }

    /// One page of software after `cursor`, with each row's state, step and issue count.
    pub async fn list(
        &self,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Read<models::ArtifactList>, Error> {
        let Ok(after) = cursor.map(decode::<After>).transpose() else {
            return Ok(Read::BadCursor);
        };
        if after
            .as_ref()
            .is_some_and(|after| has_nul(&[&after.name, &after.version]))
        {
            return Ok(Read::BadCursor);
        }
        let db_present = self.db_present()?;
        let mut transaction = self.snapshot().await?;
        let reported = deployment::reported(&mut transaction).await?;
        let (rows, counts) = store::page(
            &mut transaction,
            after.as_ref(),
            i64::from(limit),
            self.stale_after,
        )
        .await?;
        let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
        let jobs = store::jobs(&mut transaction, &ids).await?;
        transaction.commit().await?;
        let mut page = models::Page::new(counts.total);
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| {
                encode(&After {
                    deployed: row.deployed,
                    name: row.name.clone(),
                    version: row.version.clone(),
                    id: row.id,
                })
            });
        }
        let items = rows
            .into_iter()
            .map(|row| {
                let open = jobs_of(&jobs, row.id);
                item(row, &open, db_present, reported)
            })
            .collect::<Result<_, _>>()?;
        let mut list = models::ArtifactList::new(items, page);
        list.deployment = reported.then(|| {
            models::DeploymentCounts::new(counts.deployed, counts.total - counts.deployed)
        });
        Ok(Read::Found(list))
    }

    /// One artifact in scope with its packages, failure, trend and provenance.
    pub async fn detail(&self, id: Uuid) -> Result<Read<models::ArtifactDetail>, Error> {
        let current = self.feeds.current().map_err(posture_error)?;
        let mut transaction = self.snapshot().await?;
        let Some(found) = store::detail(&mut transaction, id, self.stale_after).await? else {
            return Ok(Read::NotFound);
        };
        let reported = deployment::reported(&mut transaction).await?;
        let locations = if reported && found.row.artifact_type == "image" {
            Some(deployment::locations(&mut transaction, &found.digest, self.stale_after).await?)
        } else {
            None
        };
        let jobs = store::jobs(&mut transaction, &[id]).await?;
        let trend = trend::read(&mut transaction, Some(id)).await?;
        let end_of_life = end_of_life::detail(self, &mut transaction, id, &found).await?;
        let signature = signature::read(&mut transaction, id).await?;
        transaction.commit().await?;
        let open: Vec<&Job> = jobs.iter().collect();
        let facts = detail::Facts {
            current_db: current.as_ref().map(|db| db.version.as_str()),
            db_stale_after: self.db_stale_after,
            db_failure: self.feeds.failure(),
            reenumerate: self.reenumerate,
            reported,
            end_of_life,
            signature: signature
                .unwrap_or_else(|| models::ArtifactSignature::new("pending".into())),
        };
        let answer = detail::answer(found, &open, &trend, locations, &facts)?;
        Ok(Read::Found(answer))
    }

    /// One page of the stored SBOM's packages.
    pub async fn packages(
        &self,
        id: Uuid,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Read<models::ArtifactPackageList>, Error> {
        let Ok(after) = cursor.map(decode::<PackageAfter>).transpose() else {
            return Ok(Read::BadCursor);
        };
        let texts = |after: &PackageAfter| {
            has_nul(&[
                &after.name,
                &after.version,
                &after.package_type,
                &after.purl,
            ])
        };
        if after.as_ref().is_some_and(texts) {
            return Ok(Read::BadCursor);
        }
        let mut transaction = self.snapshot().await?;
        if !store::in_scope(&mut transaction, id).await? {
            return Ok(Read::NotFound);
        }
        let (rows, total) =
            trail::packages(&mut transaction, id, after.as_ref(), i64::from(limit)).await?;
        let joined =
            end_of_life::join(&mut transaction, rows.iter().map(|row| row.purl.as_str())).await?;
        transaction.commit().await?;
        let mut page = models::Page::new(total);
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| {
                encode(&PackageAfter {
                    name: row.name.clone(),
                    version: row.version.clone(),
                    package_type: row.package_type.clone(),
                    purl: row.purl.clone(),
                })
            });
        }
        let items = rows
            .into_iter()
            .map(|row| joined.item(row))
            .collect::<Result<_, Error>>()?;
        Ok(Read::Found(models::ArtifactPackageList::new(items, page)))
    }

    /// One page of the ledger entries about the artifact, newest first.
    pub async fn audit_trail(
        &self,
        id: Uuid,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Read<models::AuditEntryList>, Error> {
        let Ok(after) = cursor.map(decode::<EntryAfter>).transpose() else {
            return Ok(Read::BadCursor);
        };
        if after.as_ref().is_some_and(|after| !after.in_range()) {
            return Ok(Read::BadCursor);
        }
        let mut transaction = self.snapshot().await?;
        if !store::in_scope(&mut transaction, id).await? {
            return Ok(Read::NotFound);
        }
        let (rows, total) =
            trail::entries(&mut transaction, id, after.as_ref(), i64::from(limit)).await?;
        transaction.commit().await?;
        let mut page = models::Page::new(total);
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| {
                encode(&EntryAfter {
                    recorded_us: row.recorded_us,
                    seq: row.seq,
                })
            });
        }
        let items = rows
            .iter()
            .map(|row| {
                let recorded = time(row.recorded_us).map_err(posture_error)?;
                let mut entry = models::AuditEntry::new(
                    row.id,
                    recorded,
                    row.entry_type.clone(),
                    row.actor.clone(),
                    row.tool_versions()?,
                );
                entry.finding_count = row.finding_count;
                Ok(entry)
            })
            .collect::<Result<_, Error>>()?;
        Ok(Read::Found(models::AuditEntryList::new(items, page)))
    }

    /// Check again; false outside scope.
    pub async fn check(&self, id: Uuid, requester: &Requester<'_>) -> Result<bool, Error> {
        check::check(&self.pool, &self.queue, id, requester).await
    }

    /// Try again on a failing connection; false for no connection.
    pub async fn retry(&self, id: Uuid) -> Result<bool, Error> {
        check::retry(&self.pool, &self.queue, id).await
    }
}

fn posture_error(error: impl Into<crate::posture::Error>) -> Error {
    Error::Posture(error.into())
}

/// A cursor is its sort key as base64url JSON: opaque to clients, checked when read back.
fn encode<T: Serialize>(after: &T) -> Option<String> {
    serde_json::to_vec(after)
        .ok()
        .map(|json| URL_SAFE_NO_PAD.encode(json))
}

fn decode<T: DeserializeOwned>(cursor: &str) -> Result<T, ()> {
    let json = URL_SAFE_NO_PAD.decode(cursor).map_err(|_| ())?;
    serde_json::from_slice(&json).map_err(|_| ())
}

/// Postgres text refuses NUL, so a forged cursor with one would be a server error.
fn has_nul(texts: &[&String]) -> bool {
    texts.iter().any(|text| text.contains('\0'))
}

/// Keeps `optional_time` in reach of the detail answer.
fn at(microseconds: Option<i64>) -> Result<Option<jiff::Timestamp>, Error> {
    optional_time(microseconds).map_err(posture_error)
}

#[cfg(test)]
mod tests;
