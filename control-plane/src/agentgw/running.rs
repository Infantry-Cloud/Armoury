//! Each cluster's running inventory (Story 3.2): the rows that a snapshot or a delta leaves open, the
//! last heartbeat; `page` holds the cursor pages of `listClusterContainers`. Rows are ended, never deleted.

use std::collections::BTreeMap;

use agent_proto::v1::PodContainers;
use sqlx::PgConnection;
use uuid::Uuid;

use super::Error;

mod page;
pub use page::{Page, Row};

/// One running container as stored; `digest` is `None` exactly when it is unresolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub pod_uid: String,
    pub namespace: String,
    pub workload_kind: String,
    pub workload_name: String,
    pub pod: String,
    pub container: String,
    pub image: String,
    pub digest: Option<String>,
}

/// Why a report is refused before anything is written.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(pub &'static str);

/// The rows of `pods`, one per pod UID and container (the last one wins).
pub fn sightings(pods: &[PodContainers]) -> Result<Vec<Sighting>, Invalid> {
    let mut rows = BTreeMap::new();
    for pod in pods {
        if pod.pod_uid.is_empty() {
            return Err(Invalid("a pod without a UID"));
        }
        for container in &pod.containers {
            let texts = [
                &pod.pod_uid,
                &pod.namespace,
                &pod.workload_kind,
                &pod.workload_name,
                &pod.pod,
                &container.name,
                &container.image,
            ];
            // PostgreSQL text refuses NUL, so one would fail the whole transaction anyway.
            if texts.iter().any(|text| text.contains('\0')) {
                return Err(Invalid("a text holds NUL"));
            }
            let sighting = Sighting {
                pod_uid: pod.pod_uid.clone(),
                namespace: pod.namespace.clone(),
                workload_kind: pod.workload_kind.clone(),
                workload_name: pod.workload_name.clone(),
                pod: pod.pod.clone(),
                container: container.name.clone(),
                image: container.image.clone(),
                digest: resolved(container.unresolved, &container.digest),
            };
            rows.insert((pod.pod_uid.clone(), container.name.clone()), sighting);
        }
    }
    Ok(rows.into_values().collect())
}

/// A digest only in the `sha256:<64 hex>` form; anything else keeps the row as unresolved.
fn resolved(unresolved: bool, digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    let valid = hex.len() == 64
        && hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    (!unresolved && valid).then(|| digest.to_owned())
}

/// Which open rows a write may end: every row of the cluster (a snapshot), or those of some pods.
pub enum Scope<'a> {
    Cluster,
    Pods(&'a [String]),
}

/// Ends the open rows in `scope` that `seen` does not hold as they are, then opens the new ones;
/// an unchanged row stays open and keeps its `first_seen_at`.
pub async fn apply(
    sql: &mut PgConnection,
    cluster: Uuid,
    scope: Scope<'_>,
    seen: &[Sighting],
) -> Result<(), Error> {
    let column = |pick: fn(&Sighting) -> &str| -> Vec<String> {
        seen.iter().map(|row| pick(row).to_owned()).collect()
    };
    let (uids, namespaces, kinds, names) = (
        column(|row| &row.pod_uid),
        column(|row| &row.namespace),
        column(|row| &row.workload_kind),
        column(|row| &row.workload_name),
    );
    let (pods, containers, images) = (
        column(|row| &row.pod),
        column(|row| &row.container),
        column(|row| &row.image),
    );
    let digests: Vec<Option<String>> = seen.iter().map(|row| row.digest.clone()).collect();
    let pod_scope: Option<&[String]> = match scope {
        Scope::Cluster => None,
        Scope::Pods(uids) => Some(uids),
    };
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE agentgw.containers c SET ended_at = GREATEST(now(), c.first_seen_at) \
         WHERE c.cluster_id = $1 AND c.ended_at IS NULL \
           AND ($10::text[] IS NULL OR c.pod_uid = ANY($10)) \
           AND NOT EXISTS (SELECT 1 FROM {INCOMING} WHERE i.pod_uid = c.pod_uid \
             AND i.container = c.container AND i.namespace = c.namespace \
             AND i.workload_kind = c.workload_kind AND i.workload_name = c.workload_name \
             AND i.pod = c.pod AND i.image = c.image AND i.digest IS NOT DISTINCT FROM c.digest)"
    )))
    .bind(cluster)
    .bind(&uids)
    .bind(&namespaces)
    .bind(&kinds)
    .bind(&names)
    .bind(&pods)
    .bind(&containers)
    .bind(&images)
    .bind(&digests)
    .bind(pod_scope)
    .execute(&mut *sql)
    .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO agentgw.containers (cluster_id, pod_uid, namespace, workload_kind, \
         workload_name, pod, container, image, digest, unresolved) \
         SELECT $1, i.pod_uid, i.namespace, i.workload_kind, i.workload_name, i.pod, i.container, \
           i.image, i.digest, i.digest IS NULL FROM {INCOMING} \
         ON CONFLICT (cluster_id, pod_uid, container) WHERE ended_at IS NULL DO NOTHING"
    )))
    .bind(cluster)
    .bind(&uids)
    .bind(&namespaces)
    .bind(&kinds)
    .bind(&names)
    .bind(&pods)
    .bind(&containers)
    .bind(&images)
    .bind(&digests)
    .execute(sql)
    .await?;
    Ok(())
}

/// The reported rows as a table `i`, from the arrays `$2` to `$9`.
const INCOMING: &str = "unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], \
     $7::text[], $8::text[], $9::text[]) AS i(pod_uid, namespace, workload_kind, workload_name, \
     pod, container, image, digest)";

/// Records a heartbeat of `cluster` at the database's time.
pub async fn heartbeat(sql: &mut PgConnection, cluster: Uuid) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO agentgw.heartbeats (cluster_id, last_heartbeat_at) VALUES ($1, now()) \
         ON CONFLICT (cluster_id) DO UPDATE SET last_heartbeat_at = EXCLUDED.last_heartbeat_at",
    )
    .bind(cluster)
    .execute(sql)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
