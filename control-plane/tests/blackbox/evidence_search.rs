//! Story 2.1 AC 6 helper: the ledger and the history tables that hold a value, for the tests that
//! search them for a credential.

use sqlx::{AssertSqlSafe, PgConnection, query_scalar};

use super::{TestResult, evidence::LEDGER};

/// The history table of the connections (Story 2.2).
pub const CONNECTIONS_HISTORY: &str = "inventory.connections_history";

/// The ledger and every history table: the partitioned parents, so each month is read.
const EVIDENCE_TABLES: &str = "SELECT format('%I.%I', n.nspname, c.relname) \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE c.relkind = 'p' AND NOT c.relispartition \
       AND ((n.nspname = 'evidence' AND c.relname = 'ledger') OR c.relname LIKE '%\\_history') \
     ORDER BY 1";

/// The ledger and every history table that holds `value` in the text of a row.
pub async fn evidence_holding(sql: &mut PgConnection, value: &str) -> TestResult<Vec<String>> {
    let tables: Vec<String> = query_scalar(EVIDENCE_TABLES).fetch_all(&mut *sql).await?;
    for searched in [LEDGER, CONNECTIONS_HISTORY, "inventory.artifacts_history"] {
        assert!(
            tables.iter().any(|name| name == searched),
            "the search reads {searched}: {tables:?}"
        );
    }
    // The name is `format('%I.%I')` text; hexadecimal and base64 have no wildcard, so LIKE reads them literally.
    assert!(!value.contains(['%', '_', '\\']), "a LIKE wildcard");
    let mut holding = Vec::new();
    for table in tables {
        let statement = format!(
            "SELECT count(*) FROM {table} AS stored WHERE stored::text LIKE '%' || $1 || '%'"
        );
        let rows: i64 = query_scalar(AssertSqlSafe(statement))
            .bind(value)
            .fetch_one(&mut *sql)
            .await?;
        if rows > 0 {
            holding.push(table);
        }
    }
    Ok(holding)
}
