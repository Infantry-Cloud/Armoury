//! Connection rows: one transaction per save (row, sealed credential, ledger entry, River job).

mod row;

use armoury_httpapi::models;
use riverqueue::{Client, JobState, database::begin_postgres};
use serde_json::json;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{Error, Target, enumerate::Enumerate};
use crate::{
    evidence::{self, Person},
    keyring::Sealed,
};
use row::{Row, fetch};

/// What a save does with the stored credential.
pub enum CredentialChange {
    Replace(Sealed),
    Remove,
    Keep,
}

/// The connection rows; `main.rs` builds it with the shared pool.
#[derive(Clone, Debug)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// One page after the connection `after`, oldest first (UUIDv7 IDs sort by creation), and the total.
    pub async fn list(
        &self,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<(Vec<models::Connection>, i64), Error> {
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE $1::uuid IS NULL OR c.id > $1 ORDER BY c.id LIMIT $2",
            row::SELECT
        )))
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.connections")
            .fetch_one(&self.pool)
            .await?;
        let items = rows
            .into_iter()
            .map(row::connection)
            .collect::<Result<_, _>>()?;
        Ok((items, total))
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<models::Connection>, Error> {
        fetch(&mut *self.pool.acquire().await?, id).await
    }

    /// The stored target and sealed credential of a connection, for a test or an enumeration.
    pub async fn target(&self, id: Uuid) -> Result<Option<(Target, Option<Sealed>)>, Error> {
        let Some(connection) = self.get(id).await? else {
            return Ok(None);
        };
        let input = models::ConnectionInput {
            kind: Some(connection.kind),
            repositories: Some(connection.repositories),
            ..models::ConnectionInput::new(
                connection.url,
                connection.auth_type,
                connection.discovery_mode,
            )
        };
        let target = super::validate::target(&input).map_err(|reason| Error::UnknownValue {
            field: "connection",
            value: reason,
        })?;
        Ok(Some((target, self.sealed(id).await?)))
    }

    pub async fn sealed(&self, id: Uuid) -> Result<Option<Sealed>, Error> {
        let row: Option<(String, Vec<u8>, Vec<u8>)> = sqlx::query_as(
            "SELECT key_id, wrapped_key, ciphertext FROM inventory.connection_credentials \
             WHERE connection_id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(key_id, wrapped_key, ciphertext)| Sealed {
            key_id,
            wrapped_key,
            ciphertext,
        }))
    }

    /// The row, its credential, `connection.created` and the enumeration job, in one transaction.
    pub async fn create(
        &self,
        queue: &Client,
        id: Uuid,
        target: &Target,
        credential: CredentialChange,
        person: &Person,
    ) -> Result<models::Connection, Error> {
        let mut transaction = begin_postgres(&self.pool).await?;
        sqlx::query(
            "INSERT INTO inventory.connections (id, kind, url, auth_type, discovery_mode, provider, \
             repositories, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(target.kind.to_string())
        .bind(target.url.as_str())
        .bind(target.auth_type.to_string())
        .bind(target.mode.to_string())
        .bind(provider(target))
        .bind(&target.repositories)
        .bind(&person.actor)
        .execute(&mut *transaction)
        .await?;
        write_credential(&mut transaction, id, credential).await?;
        record(
            &mut transaction,
            "connection.created",
            id,
            target,
            true,
            person,
        )
        .await?;
        queue
            .insert(Enumerate { connection_id: id })
            .tx(&mut transaction)
            .await?;
        let saved = fetch(&mut transaction, id).await?;
        transaction.commit().await?;
        saved.ok_or(Error::Sql(sqlx::Error::RowNotFound))
    }

    /// Replaces the row (status `pending`, progress cleared; never its kind) and enqueues a fresh
    /// job; None when absent.
    pub async fn update(
        &self,
        queue: &Client,
        id: Uuid,
        target: &Target,
        credential: CredentialChange,
        person: &Person,
    ) -> Result<Option<models::Connection>, Error> {
        let mut transaction = begin_postgres(&self.pool).await?;
        let updated = sqlx::query(
            "UPDATE inventory.connections SET url = $2, auth_type = $3, discovery_mode = $4, \
             provider = $5, repositories = $6, status = 'pending', last_error_code = NULL, \
             last_error_message = NULL, last_error_at = NULL, next_retry_at = NULL WHERE id = $1",
        )
        .bind(id)
        .bind(target.url.as_str())
        .bind(target.auth_type.to_string())
        .bind(target.mode.to_string())
        .bind(provider(target))
        .bind(&target.repositories)
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            return Ok(None);
        }
        let replaced = !matches!(credential, CredentialChange::Keep);
        write_credential(&mut transaction, id, credential).await?;
        sqlx::query("DELETE FROM inventory.enumeration_progress WHERE connection_id = $1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        record(
            &mut transaction,
            "connection.updated",
            id,
            target,
            replaced,
            person,
        )
        .await?;
        let job = queue
            .insert(Enumerate { connection_id: id })
            .tx(&mut transaction)
            .await?;
        // One job per connection. A waiting one gives way to a fresh job, so the edit starts with
        // no failures behind it (first wait 1 min); a running one sees the change and starts again.
        if job.unique_skipped_as_duplicate && job.job.row.state != JobState::Running {
            queue.jobs().cancel(job.id()).tx(&mut transaction).await?;
            queue
                .insert(Enumerate { connection_id: id })
                .tx(&mut transaction)
                .await?;
        }
        let saved = fetch(&mut transaction, id).await?;
        transaction.commit().await?;
        Ok(saved)
    }

    /// Deletes the row (its credential and progress with it); artifacts stay without a connection.
    pub async fn delete(&self, id: Uuid, person: &Person) -> Result<bool, Error> {
        let mut transaction = self.pool.begin().await?;
        let url: Option<String> =
            sqlx::query_scalar("DELETE FROM inventory.connections WHERE id = $1 RETURNING url")
                .bind(id)
                .fetch_optional(&mut *transaction)
                .await?;
        let Some(url) = url else {
            return Ok(false);
        };
        let fact = evidence::Fact {
            entry_type: "connection.deleted",
            subject: format!("connection:{id}"),
            payload: json!({"id": id, "url": url, "user_name": person.name}),
            payload_digest: None,
            tool_versions: json!({}),
            actor: &person.actor,
        };
        evidence::append(&mut transaction, &fact).await?;
        transaction.commit().await?;
        Ok(true)
    }
}

fn provider(target: &Target) -> Option<String> {
    target
        .provider
        .as_ref()
        .map(|provider| provider.provider().to_string())
}

async fn write_credential(
    transaction: &mut Transaction<'static, Postgres>,
    id: Uuid,
    change: CredentialChange,
) -> Result<(), Error> {
    match change {
        CredentialChange::Keep => {}
        CredentialChange::Remove => {
            sqlx::query("DELETE FROM inventory.connection_credentials WHERE connection_id = $1")
                .bind(id)
                .execute(&mut **transaction)
                .await?;
        }
        CredentialChange::Replace(sealed) => {
            sqlx::query(
                "INSERT INTO inventory.connection_credentials (connection_id, key_id, wrapped_key, \
                 ciphertext) VALUES ($1, $2, $3, $4) ON CONFLICT (connection_id) DO UPDATE SET \
                 key_id = EXCLUDED.key_id, wrapped_key = EXCLUDED.wrapped_key, \
                 ciphertext = EXCLUDED.ciphertext",
            )
            .bind(id)
            .bind(&sealed.key_id)
            .bind(&sealed.wrapped_key)
            .bind(&sealed.ciphertext)
            .execute(&mut **transaction)
            .await?;
        }
    }
    Ok(())
}

/// The ledger entry of a save: the connection's settings and whether its credentials changed.
async fn record(
    transaction: &mut PgConnection,
    entry_type: &str,
    id: Uuid,
    target: &Target,
    credentials_changed: bool,
    person: &Person,
) -> Result<(), Error> {
    let fact = evidence::Fact {
        entry_type,
        subject: format!("connection:{id}"),
        payload: json!({
            "id": id,
            "kind": target.kind.to_string(),
            "url": target.url.as_str(),
            "auth_type": target.auth_type.to_string(),
            "discovery_mode": target.mode.to_string(),
            "provider": provider(target),
            "repositories": target.repositories,
            "credentials_changed": credentials_changed,
            "user_name": person.name,
        }),
        payload_digest: None,
        tool_versions: json!({}),
        actor: &person.actor,
    };
    evidence::append(transaction, &fact).await?;
    Ok(())
}
