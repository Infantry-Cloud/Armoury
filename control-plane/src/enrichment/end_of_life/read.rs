//! The current end-of-life snapshot and its cycles for some purl keys, read in the caller's transaction.

use std::collections::HashMap;

use jiff::civil::Date;
use sqlx::PgConnection;

use super::Cycle;

/// The current snapshot, and the server's UTC date that a status is judged on.
#[derive(Debug, Clone)]
pub struct Current {
    pub id: i64,
    pub version: String,
    pub retrieved_us: i64,
    pub today: Date,
}

#[derive(sqlx::FromRow)]
struct CurrentRow {
    id: i64,
    version: String,
    retrieved_us: i64,
    today: String,
}

#[derive(sqlx::FromRow)]
struct CycleRow {
    purl: String,
    product: String,
    cycle: String,
    eol_from: Option<String>,
    is_eol: bool,
}

/// The current snapshot; None before the first.
pub async fn current(connection: &mut PgConnection) -> Result<Option<Current>, sqlx::Error> {
    let row: Option<CurrentRow> = sqlx::query_as(
        "SELECT id, version, floor(extract(epoch FROM retrieved_at) * 1000000)::bigint AS retrieved_us, \
         ((now() AT TIME ZONE 'UTC')::date)::text AS today \
         FROM enrichment.snapshots WHERE source = 'end_of_life' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(connection)
    .await?;
    row.map(|row| {
        Ok(Current {
            id: row.id,
            version: row.version,
            retrieved_us: row.retrieved_us,
            today: date(&row.today)?,
        })
    })
    .transpose()
}

/// The cycles of snapshot `id` under each of `keys`.
pub async fn cycles(
    connection: &mut PgConnection,
    id: i64,
    keys: &[String],
) -> Result<HashMap<String, Vec<Cycle>>, sqlx::Error> {
    let rows: Vec<CycleRow> = sqlx::query_as(
        "SELECT purl, product, cycle, eol_from::text AS eol_from, is_eol FROM enrichment.end_of_life \
         WHERE snapshot_id = $1 AND purl = ANY($2)",
    )
    .bind(id)
    .bind(keys)
    .fetch_all(connection)
    .await?;
    let mut cycles: HashMap<String, Vec<Cycle>> = HashMap::new();
    for row in rows {
        let eol_from = row.eol_from.as_deref().map(date).transpose()?;
        cycles.entry(row.purl).or_default().push(Cycle {
            product: row.product,
            cycle: row.cycle,
            eol_from,
            is_eol: row.is_eol,
        });
    }
    Ok(cycles)
}

fn date(text: &str) -> Result<Date, sqlx::Error> {
    text.parse()
        .map_err(|error: jiff::Error| sqlx::Error::Decode(Box::new(error)))
}
