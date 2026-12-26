//! The ledger reads of the audit trail in SQL: one page of what the filters match, its total and one entry.

use sqlx::{FromRow, PgConnection, Postgres, QueryBuilder};
use uuid::Uuid;

use super::{After, Filters, names};

/// One entry `l` as `Row` reads it, with the parts of its content that name its subject.
const COLUMNS: &str = "l.id, l.seq, \
     floor(extract(epoch FROM l.recorded_at) * 1000000)::bigint AS recorded_us, l.entry_type, \
     l.subject, l.tool_versions::text AS tool_versions, l.supersedes, \
     ARRAY(SELECT n.id FROM evidence.ledger n WHERE n.supersedes = l.id ORDER BY n.seq) AS superseded_by, \
     CASE WHEN l.actor LIKE 'user:%' THEN coalesce(l.payload->>'user_name', \
     l.payload->>'changed_by', substr(l.actor, 6)) \
     WHEN l.actor LIKE 'agent:%' THEN 'armoury-agent' ELSE 'armoury' END AS actor, \
     l.payload->>'finding_count' AS finding_count, l.payload->>'status' AS status, \
     l.payload->>'justification' AS justification, l.payload->>'url' AS url, \
     l.payload->>'vendor' AS vendor, l.payload->>'name' AS name, l.payload->>'repository' AS repository, \
     l.payload->>'version' AS version, l.payload->>'vulnerability_id' AS vulnerability_id, \
     l.payload->'package'->>'name' AS package_name, \
     l.payload->'package'->>'version' AS package_version, \
     l.payload->'software'->>'name' AS software_name, \
     l.payload->'software'->>'version' AS software_version";

/// One ledger entry; the content parts are absent where the entry has none.
#[derive(Debug, Default, FromRow)]
pub struct Row {
    pub id: Uuid,
    pub seq: i64,
    pub recorded_us: i64,
    pub entry_type: String,
    pub subject: String,
    pub tool_versions: String,
    pub supersedes: Option<Uuid>,
    pub superseded_by: Vec<Uuid>,
    pub actor: String,
    pub finding_count: Option<String>,
    pub status: Option<String>,
    pub justification: Option<String>,
    pub url: Option<String>,
    pub vendor: Option<String>,
    pub name: Option<String>,
    pub repository: Option<String>,
    pub version: Option<String>,
    pub vulnerability_id: Option<String>,
    pub package_name: Option<String>,
    pub package_version: Option<String>,
    /// The one piece of software that a decision covers, as recorded.
    pub software_name: Option<String>,
    pub software_version: Option<String>,
}

/// One entry with what it recorded.
#[derive(Debug, FromRow)]
pub struct Whole {
    #[sqlx(flatten)]
    pub row: Row,
    pub content: Option<String>,
    pub payload_digest: Option<String>,
}

fn matching(sql: &mut QueryBuilder<Postgres>, filters: &Filters) {
    sql.push(" FROM evidence.ledger l WHERE true");
    if let Some(entry_type) = &filters.entry_type {
        sql.push(" AND l.entry_type = ")
            .push_bind(entry_type.clone());
    }
    if let Some(subjects) = &filters.subjects {
        sql.push(" AND l.subject = ANY (")
            .push_bind(subjects.clone())
            .push(")");
    }
    if let Some(kind) = filters.kind {
        let (known, prefixes) = names::prefixes(kind);
        sql.push(" AND (split_part(l.subject, ':', 1) = ANY (")
            .push_bind(prefixes)
            .push(")) = ")
            .push_bind(known);
    }
    for (sign, time) in [(">=", filters.from_us), ("<", filters.to_us)] {
        if let Some(time) = time {
            sql.push(format_args!(" AND l.recorded_at {sign} "));
            push_time(sql, time);
        }
    }
}

fn push_time(sql: &mut QueryBuilder<Postgres>, microseconds: i64) {
    sql.push("'epoch'::timestamptz + ")
        .push_bind(microseconds)
        .push(" * interval '1 microsecond'");
}

/// One page of the entries that match, newest first, and their total.
/// ponytail: the count reads every match for each page; a stored count is the upgrade.
pub async fn page(
    connection: &mut PgConnection,
    filters: &Filters,
    after: Option<&After>,
    limit: i64,
) -> sqlx::Result<(Vec<Row>, i64)> {
    let mut count = QueryBuilder::new("SELECT count(*)");
    matching(&mut count, filters);
    let total = count
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await?;
    let mut rows = QueryBuilder::new("SELECT ");
    rows.push(COLUMNS);
    matching(&mut rows, filters);
    // NOTE: the key of the table, as a tampered ledger can hold one `seq` twice.
    if let Some(after) = after {
        rows.push(" AND (l.seq, l.recorded_at) < (")
            .push_bind(after.seq)
            .push(", ");
        push_time(&mut rows, after.recorded_us);
        rows.push(")");
    }
    rows.push(" ORDER BY l.seq DESC, l.recorded_at DESC LIMIT ")
        .push_bind(limit);
    let rows = rows.build_query_as().fetch_all(connection).await?;
    Ok((rows, total))
}

pub async fn entry(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Whole>> {
    let mut sql = QueryBuilder::new("SELECT ");
    sql.push(COLUMNS)
        .push(
            ", jsonb_pretty(l.payload) AS content, l.payload_digest \
             FROM evidence.ledger l WHERE l.id = ",
        )
        .push_bind(id)
        .push(" ORDER BY l.seq LIMIT 1");
    sql.build_query_as().fetch_optional(connection).await
}
