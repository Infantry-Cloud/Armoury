//! The cluster rows and token hashes; each change writes its ledger entry in the same transaction.

use std::time::Duration;

use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::{Config, Connection, Error, authority::Issued};
use crate::evidence::{self, Person};

/// The cluster columns, with its last heartbeat, that heartbeat's age by the database clock and its transport.
const COLUMNS: &str = "id, name, state, generation, \
     floor(extract(epoch FROM created_at) * 1000000)::bigint AS created_us, \
     floor(extract(epoch FROM revoked_at) * 1000000)::bigint AS revoked_us, \
     (SELECT floor(extract(epoch FROM h.last_heartbeat_at) * 1000000)::bigint \
        FROM agentgw.heartbeats h WHERE h.cluster_id = clusters.id) AS last_seen_us, \
     (SELECT floor(extract(epoch FROM now() - h.last_heartbeat_at) * 1000000)::bigint \
        FROM agentgw.heartbeats h WHERE h.cluster_id = clusters.id) AS quiet_us, \
     (SELECT h.transport FROM agentgw.heartbeats h WHERE h.cluster_id = clusters.id) AS transport";

/// One cluster as stored; it never holds a token or a key.
#[derive(Clone, Debug, FromRow)]
pub struct Cluster {
    pub id: Uuid,
    pub name: String,
    pub state: String,
    pub generation: i64,
    pub created_us: i64,
    pub revoked_us: Option<i64>,
    /// The last heartbeat in Unix µs, and how long ago the database clock says it was.
    pub last_seen_us: Option<i64>,
    pub quiet_us: Option<i64>,
    /// `grpc` or `long_poll`: how the last heartbeat arrived (Story 3.4).
    pub transport: Option<String>,
}

impl Cluster {
    /// True when a certificate of `generation` is current: the same rule as `admitted`, on a read row.
    pub fn admits(&self, generation: i64) -> bool {
        self.state == "enrolled" && self.generation == generation
    }

    /// The connection of an enrolled cluster; `None` in another state.
    pub fn connection(&self, config: &Config) -> Option<Connection> {
        // A heartbeat ahead of the database clock (a clock step) is as fresh as now.
        let quiet = self
            .quiet_us
            .map(|quiet| Duration::from_micros(u64::try_from(quiet).unwrap_or(0)));
        (self.state == "enrolled").then(|| config.connection(quiet))
    }

    /// Since when the rows read stale: the revocation, else the last heartbeat of a quiet cluster.
    pub fn stale_as_of_us(&self, config: &Config) -> Option<i64> {
        match self.connection(config) {
            Some(Connection::Stale | Connection::Disconnected) => self.last_seen_us,
            _ => self.revoked_us,
        }
    }
}

/// Why a presented token gives no certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenRefusal {
    Unknown,
    Used,
    Expired,
}

pub async fn list(sql: &mut PgConnection) -> Result<Vec<Cluster>, Error> {
    let statement = format!("SELECT {COLUMNS} FROM agentgw.clusters ORDER BY created_at, id");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .fetch_all(sql)
        .await?)
}

/// A pending cluster; `None` when the name is in use.
pub async fn create(
    sql: &mut PgConnection,
    name: &str,
    person: &Person,
) -> Result<Option<Cluster>, Error> {
    let statement = format!(
        "INSERT INTO agentgw.clusters (id, name, created_by) VALUES ($1, $2, $3) \
         ON CONFLICT (name) DO NOTHING RETURNING {COLUMNS}"
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(Uuid::now_v7())
        .bind(name)
        .bind(&person.actor)
        .fetch_optional(sql)
        .await?)
}

/// The cluster `id`, read without a lock.
pub async fn find(sql: &mut PgConnection, id: Uuid) -> Result<Option<Cluster>, Error> {
    let statement = format!("SELECT {COLUMNS} FROM agentgw.clusters WHERE id = $1");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(id)
        .fetch_optional(sql)
        .await?)
}

/// The cluster `id`, locked for this transaction.
pub async fn lock(sql: &mut PgConnection, id: Uuid) -> Result<Option<Cluster>, Error> {
    let statement = format!("SELECT {COLUMNS} FROM agentgw.clusters WHERE id = $1 FOR UPDATE");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(id)
        .fetch_optional(sql)
        .await?)
}

/// Stores the hash of a new token of `cluster`, replacing an unused one; returns its end in Unix µs.
pub async fn add_token(
    sql: &mut PgConnection,
    cluster: &Cluster,
    hash: &[u8; 32],
    lifetime: Duration,
    person: &Person,
) -> Result<i64, Error> {
    remove_unused_tokens(sql, cluster.id).await?;
    let expires_us: i64 = sqlx::query_scalar(
        "INSERT INTO agentgw.enrollment_tokens (hash, cluster_id, expires_at) \
         VALUES ($1, $2, now() + make_interval(secs => $3)) \
         RETURNING floor(extract(epoch FROM expires_at) * 1000000)::bigint",
    )
    .bind(hash.as_slice())
    .bind(cluster.id)
    .bind(lifetime.as_secs_f64())
    .fetch_one(&mut *sql)
    .await?;
    let payload = json!({
        "id": cluster.id,
        "name": cluster.name,
        "expires_at": rfc3339(expires_us),
        "user_name": person.name,
    });
    record(
        sql,
        "cluster.enrollment_created",
        cluster.id,
        payload,
        &person.actor,
    )
    .await?;
    Ok(expires_us)
}

/// Revokes `cluster`: the revocation time, a new generation, and no unused token any more.
pub async fn revoke(
    sql: &mut PgConnection,
    cluster: &Cluster,
    person: &Person,
) -> Result<Cluster, Error> {
    remove_unused_tokens(sql, cluster.id).await?;
    let statement = format!(
        "UPDATE agentgw.clusters SET state = 'revoked', revoked_at = now(), \
         generation = generation + 1 WHERE id = $1 RETURNING {COLUMNS}"
    );
    let revoked: Cluster = sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(cluster.id)
        .fetch_one(&mut *sql)
        .await?;
    let payload = json!({
        "id": revoked.id,
        "name": revoked.name,
        "generation": revoked.generation,
        "revoked_at": revoked.revoked_us.map(rfc3339),
        "user_name": person.name,
    });
    record(sql, "cluster.revoked", revoked.id, payload, &person.actor).await?;
    Ok(revoked)
}

/// Consumes the token with `hash` in one atomic update, so one of two callers wins.
pub async fn consume(
    sql: &mut PgConnection,
    hash: &[u8; 32],
) -> Result<Result<Uuid, TokenRefusal>, Error> {
    let consumed: Option<Uuid> = sqlx::query_scalar(
        "UPDATE agentgw.enrollment_tokens SET consumed_at = now() \
         WHERE hash = $1 AND consumed_at IS NULL AND expires_at > now() RETURNING cluster_id",
    )
    .bind(hash.as_slice())
    .fetch_optional(&mut *sql)
    .await?;
    if let Some(cluster) = consumed {
        return Ok(Ok(cluster));
    }
    let found: Option<(bool, bool)> = sqlx::query_as(
        "SELECT consumed_at IS NOT NULL, expires_at <= now() FROM agentgw.enrollment_tokens \
         WHERE hash = $1",
    )
    .bind(hash.as_slice())
    .fetch_optional(sql)
    .await?;
    Ok(Err(match found {
        Some((true, _)) => TokenRefusal::Used,
        Some((false, true)) => TokenRefusal::Expired,
        _ => TokenRefusal::Unknown,
    }))
}

/// Marks `cluster` enrolled under a new generation, which ends every earlier certificate.
pub async fn enrolled(sql: &mut PgConnection, cluster: Uuid) -> Result<i64, Error> {
    // The rows left open at a revocation ended then; without this they would run again until a snapshot.
    sqlx::query(
        "UPDATE agentgw.containers k SET ended_at = GREATEST(cl.revoked_at, k.first_seen_at) \
         FROM agentgw.clusters cl WHERE cl.id = k.cluster_id AND k.cluster_id = $1 \
         AND k.ended_at IS NULL AND cl.revoked_at IS NOT NULL",
    )
    .bind(cluster)
    .execute(&mut *sql)
    .await?;
    Ok(sqlx::query_scalar(
        "UPDATE agentgw.clusters SET state = 'enrolled', revoked_at = NULL, \
         generation = generation + 1 WHERE id = $1 RETURNING generation",
    )
    .bind(cluster)
    .fetch_one(sql)
    .await?)
}

/// True when a certificate of `generation` is current: the cluster is enrolled and not revoked.
pub async fn admitted(
    sql: &mut PgConnection,
    cluster: Uuid,
    generation: i64,
) -> Result<bool, Error> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT state = 'enrolled' AND generation = $2 FROM agentgw.clusters WHERE id = $1",
    )
    .bind(cluster)
    .bind(generation)
    .fetch_optional(sql)
    .await?;
    Ok(found == Some(true))
}

/// The ledger entry of an issued certificate: its fingerprint, end and generation; no key.
pub async fn record_certificate(
    sql: &mut PgConnection,
    entry_type: &str,
    cluster: Uuid,
    generation: i64,
    issued: &Issued,
) -> Result<(), Error> {
    let payload = json!({
        "id": cluster,
        "certificate_sha256": issued.sha256(),
        "not_after": rfc3339(issued.not_after.saturating_mul(1_000_000)),
        "generation": generation,
    });
    record(
        sql,
        entry_type,
        cluster,
        payload,
        &format!("agent:{cluster}"),
    )
    .await
}

fn rfc3339(microseconds: i64) -> Option<String> {
    jiff::Timestamp::from_microsecond(microseconds)
        .ok()
        .map(|at| at.to_string())
}

pub async fn remove_unused_tokens(sql: &mut PgConnection, cluster: Uuid) -> Result<(), Error> {
    sqlx::query(
        "DELETE FROM agentgw.enrollment_tokens WHERE cluster_id = $1 AND consumed_at IS NULL",
    )
    .bind(cluster)
    .execute(sql)
    .await?;
    Ok(())
}

async fn record(
    sql: &mut PgConnection,
    entry_type: &str,
    cluster: Uuid,
    payload: serde_json::Value,
    actor: &str,
) -> Result<(), Error> {
    let fact = evidence::Fact {
        entry_type,
        subject: format!("cluster:{cluster}"),
        payload,
        payload_digest: None,
        tool_versions: json!({}),
        actor,
    };
    evidence::append(sql, &fact).await?;
    Ok(())
}
