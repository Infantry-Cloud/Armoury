//! Shipped-vs-running reconciliation (Story 3.5): running rows link to the images in scope by digest
//! at query time, never through a stored link; the runtime of each digest and an artifact's locations.

use std::time::Duration;

use armoury_httpapi::models;
use sqlx::{AssertSqlSafe, PgConnection};
use uuid::Uuid;

use super::{
    at, posture_error,
    store::{MICROS, Row},
};
use crate::{inventory::Error, posture::time};

/// A copy: an open row (`k`) in a cluster (`cl`) that is not revoked; stale and disconnected count.
pub(crate) const COPY: &str = "k.ended_at IS NULL AND cl.revoked_at IS NULL";
/// When a row stopped: its end, or the revocation of its cluster for an open row.
const END: &str = "coalesce(k.ended_at, cl.revoked_at)";

/// The match rule, in one place: `artifact` is an image in scope (posture's) with the digest `digest`.
/// Never a tag or an image reference.
pub(crate) fn links(artifact: &str, digest: &str) -> String {
    format!(
        "{artifact}.artifact_type = 'image' AND {artifact}.removed_at IS NULL \
         AND {artifact}.connection_id IS NOT NULL AND {artifact}.digest = {digest}"
    )
}

/// The match of a running row whose digest is the column `digest`, as `RunningMatch` names it.
/// NOTE: qualify `digest` with its table: a bare `digest` resolves to the artifact's own column.
pub(crate) fn running_match(digest: &str) -> String {
    format!(
        "CASE WHEN {digest} IS NULL THEN 'unresolved' WHEN EXISTS (SELECT 1 FROM \
         inventory.artifacts m WHERE {}) THEN 'matched' ELSE 'unmatched' END",
        links("m", digest)
    )
}

/// The last heartbeat `h` of a stale or disconnected cluster: the `>=` boundary of
/// `agentgw::Config::connection`, from `staleAfter` (a setting, so never a client value).
fn quiet(stale_after: Duration) -> String {
    format!(
        "h.last_heartbeat_at <= now() - make_interval(secs => {})",
        stale_after.as_secs_f64()
    )
}

/// The CTE `runtime`: copies, clusters, first cluster, latest end and the as-of time of the quiet
/// clusters per running digest; empty before any report.
/// ponytail: groups every running row per request; a stored per-digest summary is the upgrade (DW-134).
pub fn runtime(stale_after: Duration) -> String {
    format!(
        "runtime AS (SELECT k.digest, count(*) FILTER (WHERE {COPY}) AS copies, \
         count(DISTINCT k.cluster_id) FILTER (WHERE {COPY}) AS clusters, \
         min(cl.name) FILTER (WHERE {COPY}) AS cluster, max({END}) AS last_end, \
         min(h.last_heartbeat_at) FILTER (WHERE {COPY} AND {}) AS as_of \
         FROM agentgw.containers k JOIN agentgw.clusters cl ON cl.id = k.cluster_id \
         LEFT JOIN agentgw.heartbeats h ON h.cluster_id = k.cluster_id \
         WHERE k.digest IS NOT NULL AND EXISTS (SELECT 1 FROM agentgw.heartbeats) \
         GROUP BY k.digest) ",
        quiet(stale_after)
    )
}

/// The runtime of the artifact `a`; `r` is NULL for one that never ran and for every non-image.
pub fn joined() -> String {
    format!("LEFT JOIN runtime r ON {}", links("a", "r.digest"))
}

/// The list columns of the runtime of `r`.
pub const COLUMNS: &str = "coalesce(r.copies, 0) AS copies, coalesce(r.clusters, 0) AS clusters, \
     r.cluster, floor(extract(epoch FROM r.last_end) * 1000000)::bigint AS last_end_us, \
     coalesce(r.copies, 0) > 0 AS deployed, \
     floor(extract(epoch FROM r.as_of) * 1000000)::bigint AS as_of_us";

/// True once any cluster agent has reported: before that, Software shows no runtime data.
pub async fn reported(connection: &mut PgConnection) -> Result<bool, Error> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM agentgw.heartbeats)")
            .fetch_one(connection)
            .await?,
    )
}

/// The deployment of a row: only an image runs, and only after any agent has reported.
pub fn deployment(row: &Row, reported: bool) -> Result<Option<models::ArtifactDeployment>, Error> {
    if !reported || row.artifact_type != "image" {
        return Ok(None);
    }
    let mut deployment = models::ArtifactDeployment::new(row.copies, row.clusters);
    if row.copies > 0 {
        deployment.cluster = row.cluster.clone();
        deployment.as_of = at(row.as_of_us)?;
    } else {
        deployment.last_deployed_at = at(row.last_end_us)?;
    }
    Ok(Some(deployment))
}

/// One workload where a digest runs or ran; times in Unix microseconds.
#[derive(Debug, sqlx::FromRow)]
pub struct Location {
    pub cluster_id: Uuid,
    pub cluster: String,
    pub namespace: String,
    pub workload_kind: String,
    pub workload_name: String,
    pub copies: i64,
    pub first_seen_us: i64,
    pub last_seen_us: i64,
    pub ended_us: Option<i64>,
    /// While it has copies in a stale or disconnected cluster: that cluster's last heartbeat.
    pub as_of_us: Option<i64>,
}

/// The locations of `digest`: running ones first by name, then past ones by the latest end; 100 at most.
/// While it has copies, last seen is the cluster's last heartbeat, else its newest copy's first sighting.
pub async fn locations(
    connection: &mut PgConnection,
    digest: &str,
    stale_after: Duration,
) -> Result<Vec<Location>, Error> {
    let micros = |value: &str| format!("floor(extract(epoch FROM {value}) {MICROS}");
    let statement = format!(
        "SELECT cluster_id, cluster, namespace, workload_kind, workload_name, copies, first_seen_us, \
         coalesce(CASE WHEN copies > 0 THEN seen_us ELSE last_end_us END, first_seen_us) \
         AS last_seen_us, CASE WHEN copies = 0 THEN last_end_us END AS ended_us, \
         CASE WHEN copies > 0 THEN quiet_us END AS as_of_us FROM (\
         SELECT k.cluster_id, cl.name AS cluster, k.namespace, k.workload_kind, k.workload_name, \
         count(*) FILTER (WHERE {COPY}) AS copies, {} AS first_seen_us, {} AS seen_us, \
         {} AS last_end_us, {} AS quiet_us FROM agentgw.containers k JOIN agentgw.clusters cl ON cl.id = k.cluster_id \
         LEFT JOIN agentgw.heartbeats h ON h.cluster_id = k.cluster_id WHERE k.digest = $1 \
         GROUP BY k.cluster_id, cl.name, k.namespace, k.workload_kind, k.workload_name) l \
         ORDER BY copies > 0 DESC, CASE WHEN copies = 0 THEN last_end_us END DESC NULLS LAST, \
         cluster, namespace, workload_kind, workload_name LIMIT 100",
        micros("min(k.first_seen_at)"),
        micros(&format!(
            "coalesce(max(h.last_heartbeat_at), max(k.first_seen_at) FILTER (WHERE {COPY}))"
        )),
        micros(&format!("max({END})")),
        micros(&format!(
            "max(h.last_heartbeat_at) FILTER (WHERE {})",
            quiet(stale_after)
        )),
    );
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .bind(digest)
        .fetch_all(connection)
        .await?)
}

impl Location {
    pub fn shown(self) -> Result<models::RunningLocation, Error> {
        let mut shown = models::RunningLocation::new(
            self.cluster_id,
            self.cluster,
            self.namespace,
            self.workload_kind,
            self.workload_name,
            self.copies,
            time(self.first_seen_us).map_err(posture_error)?,
            time(self.last_seen_us).map_err(posture_error)?,
        );
        shown.ended_at = at(self.ended_us)?;
        shown.as_of = at(self.as_of_us)?;
        Ok(shown)
    }
}
