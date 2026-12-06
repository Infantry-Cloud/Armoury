//! The connection row as the contract shows it: its kind, images (or versions) found, and times in
//! Unix microseconds.

use armoury_httpapi::models::{self, AuthType, DiscoveryMode};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::inventory::Error;

/// Columns of `Row`, read with the images found and the times in Unix microseconds.
pub const SELECT: &str = "SELECT c.id, c.kind, c.url, c.auth_type, c.discovery_mode, c.provider, c.repositories, \
     c.status, c.last_error_code, c.last_error_message, \
     floor(extract(epoch FROM c.last_success_at) * 1000000)::bigint AS last_success_us, \
     floor(extract(epoch FROM c.last_error_at) * 1000000)::bigint AS last_error_us, \
     floor(extract(epoch FROM c.next_retry_at) * 1000000)::bigint AS next_retry_us, \
     floor(extract(epoch FROM c.created_at) * 1000000)::bigint AS created_us, \
     (SELECT count(*) FROM inventory.artifacts a WHERE a.connection_id = c.id \
     AND a.removed_at IS NULL) AS images_found \
     FROM inventory.connections c";

#[derive(sqlx::FromRow)]
pub struct Row {
    id: Uuid,
    kind: String,
    url: String,
    auth_type: String,
    discovery_mode: String,
    provider: Option<String>,
    repositories: Vec<String>,
    status: String,
    last_error_code: Option<String>,
    last_error_message: Option<String>,
    last_success_us: Option<i64>,
    last_error_us: Option<i64>,
    next_retry_us: Option<i64>,
    created_us: i64,
    images_found: i64,
}

pub async fn fetch(
    executor: &mut PgConnection,
    id: Uuid,
) -> Result<Option<models::Connection>, Error> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} WHERE c.id = $1")))
        .bind(id)
        .fetch_optional(executor)
        .await?;
    row.map(connection).transpose()
}

fn parse<T: std::str::FromStr>(field: &'static str, value: String) -> Result<T, Error> {
    value
        .parse()
        .map_err(|_| Error::UnknownValue { field, value })
}

fn time(field: &'static str, microseconds: i64) -> Result<jiff::Timestamp, Error> {
    jiff::Timestamp::from_microsecond(microseconds).map_err(|_| Error::UnknownValue {
        field,
        value: microseconds.to_string(),
    })
}

pub fn connection(row: Row) -> Result<models::Connection, Error> {
    let auth_type: AuthType = parse("auth_type", row.auth_type)?;
    let mode: DiscoveryMode = parse("discovery_mode", row.discovery_mode)?;
    let mut connection = models::Connection::new(
        row.id,
        parse("kind", row.kind)?,
        row.url,
        auth_type,
        mode,
        row.repositories,
        parse("status", row.status)?,
        row.images_found,
        time("created_at", row.created_us)?,
    );
    connection.provider = row
        .provider
        .map(|value| parse("provider", value))
        .transpose()?;
    connection.last_success_at = row
        .last_success_us
        .map(|value| time("last_success_at", value))
        .transpose()?;
    connection.next_retry_at = row
        .next_retry_us
        .map(|value| time("next_retry_at", value))
        .transpose()?;
    if let (Some(code), Some(at)) = (row.last_error_code, row.last_error_us) {
        connection.last_error = Some(models::ConnectionError::new(
            parse("last_error_code", code)?,
            row.last_error_message.unwrap_or_default(),
            time("last_error_at", at)?,
        ));
    }
    Ok(connection)
}
