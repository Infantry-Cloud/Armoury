//! The cursor pages of `listClusterContainers`: one cluster's open rows with their match (Story 3.5),
//! its last heartbeat and the time its rows read stale as of, and the page as the REST API answers it.

use armoury_httpapi::models;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::super::{Config, Error, Gateway, store};
use crate::inventory::running_match;

/// One open row as `listClusterContainers` shows it.
#[derive(Debug, FromRow)]
pub struct Row {
    pub id: i64,
    pub namespace: String,
    pub workload_kind: String,
    pub workload_name: String,
    pub pod: String,
    pub container: String,
    pub image: String,
    pub digest: Option<String>,
    /// `matched`, `unmatched` or `unresolved`, by the rule of Software's reconciliation.
    pub reconciled: String,
    pub first_seen_us: i64,
}

/// Where a page starts: the sort key of the last row of the previous page.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct After {
    pub namespace: String,
    pub pod: String,
    pub container: String,
    pub id: i64,
}

/// A page of one cluster's open rows, with its heartbeat and stale-as-of times in Unix µs.
#[derive(Debug)]
pub struct Page {
    pub rows: Vec<Row>,
    pub next: Option<String>,
    pub last_heartbeat_us: Option<i64>,
    /// The revocation of a revoked cluster, or the last heartbeat of a stale or disconnected one.
    pub stale_as_of_us: Option<i64>,
}

fn timestamp(microseconds: i64) -> Result<jiff::Timestamp, Error> {
    jiff::Timestamp::from_microsecond(microseconds).map_err(|_| Error::Validity)
}

impl Row {
    fn shown(self) -> Result<models::RunningContainer, Error> {
        let mut shown = models::RunningContainer::new(
            self.namespace,
            self.workload_kind,
            self.workload_name,
            self.pod,
            self.container,
            self.image,
            self.digest.is_none(),
            self.reconciled.parse().map_err(Error::Match)?,
            timestamp(self.first_seen_us)?,
        );
        shown.digest = self.digest;
        Ok(shown)
    }
}

impl Page {
    /// The page as `listClusterContainers` answers it.
    pub fn shown(self) -> Result<models::RunningContainerList, Error> {
        let items = self
            .rows
            .into_iter()
            .map(Row::shown)
            .collect::<Result<_, _>>()?;
        let mut cursor = models::RunningContainerPage::new();
        cursor.next_cursor = self.next;
        let mut list = models::RunningContainerList::new(items, cursor);
        list.last_heartbeat_at = self.last_heartbeat_us.map(timestamp).transpose()?;
        list.stale_as_of = self.stale_as_of_us.map(timestamp).transpose()?;
        Ok(list)
    }
}

impl Gateway {
    /// One page of the open rows of `cluster`; `Ok(None)` when no cluster has this ID, and
    /// `Err(None)` when the cursor is not one this list gave or the namespace holds NUL.
    pub(in crate::agentgw) async fn containers(
        &self,
        cluster: Uuid,
        namespace: Option<&str>,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Option<Page>, Option<Error>> {
        let after = match cursor.map(decode) {
            Some(None) => return Err(None),
            Some(after) => after,
            None => None,
        };
        if namespace.is_some_and(|namespace| namespace.contains('\0')) {
            return Err(None);
        }
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|error| Some(error.into()))?;
        // One snapshot, so the cluster, the rows and the heartbeat agree.
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await
            .map_err(|error| Some(error.into()))?;
        let config = &self.config;
        let read = read(
            &mut transaction,
            config,
            cluster,
            namespace,
            after.as_ref(),
            limit,
        )
        .await;
        transaction
            .commit()
            .await
            .map_err(|error| Some(error.into()))?;
        read.map_err(Some)
    }
}

async fn read(
    sql: &mut PgConnection,
    config: &Config,
    cluster: Uuid,
    namespace: Option<&str>,
    after: Option<&After>,
    limit: u32,
) -> Result<Option<Page>, Error> {
    let Some(found) = store::find(sql, cluster).await? else {
        return Ok(None);
    };
    let statement = format!(
        "SELECT id, namespace, workload_kind, workload_name, pod, container, image, digest, \
           {} AS reconciled, floor(extract(epoch FROM first_seen_at) * 1000000)::bigint AS first_seen_us \
         FROM agentgw.containers WHERE cluster_id = $1 AND ended_at IS NULL \
           AND ($2::text IS NULL OR namespace = $2) \
           AND ($3::text IS NULL OR (namespace, pod, container, id) > ($3, $4, $5, $6)) \
         ORDER BY namespace, pod, container, id LIMIT $7",
        running_match("agentgw.containers.digest")
    );
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(cluster)
        .bind(namespace)
        .bind(after.map(|after| &after.namespace))
        .bind(after.map(|after| &after.pod))
        .bind(after.map(|after| &after.container))
        .bind(after.map(|after| after.id))
        .bind(i64::from(limit))
        .fetch_all(&mut *sql)
        .await?;
    let next = if rows.len() == limit as usize {
        rows.last().and_then(|row| {
            encode(&After {
                namespace: row.namespace.clone(),
                pod: row.pod.clone(),
                container: row.container.clone(),
                id: row.id,
            })
        })
    } else {
        None
    };
    Ok(Some(Page {
        rows,
        next,
        last_heartbeat_us: found.last_seen_us,
        stale_as_of_us: found.stale_as_of_us(config),
    }))
}

/// The cursor is the sort key as base64url JSON: opaque to clients, checked when read back.
pub(super) fn encode(after: &After) -> Option<String> {
    serde_json::to_vec(after)
        .ok()
        .map(|json| URL_SAFE_NO_PAD.encode(json))
}

/// Only a key this list could give; PostgreSQL text refuses NUL.
pub(super) fn decode(cursor: &str) -> Option<After> {
    let json = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    let after: After = serde_json::from_slice(&json).ok()?;
    let texts = [&after.namespace, &after.pod, &after.container];
    (after.id > 0 && !texts.iter().any(|text| text.contains('\0'))).then_some(after)
}
