//! Story 2.1 history table tests (`test-db` step; AC 2): what a later evidence-bearing table gets
//! from `evidence.enable_history` and `armoury migrate`: a typed copy of each closed version, a loud
//! failure when the history table lacks a column, and read-only rights for the application login.

mod blackbox;

use std::time::Duration;

use blackbox::{
    TestResult,
    database::{Store, sqlstate},
};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar, raw_sql};

const HISTORY: &str = "fixture.finding_history";
/// As a later migration makes an evidence-bearing table: `detail` holds JSON, `note` may be NULL.
const TABLE: &str = "CREATE SCHEMA fixture; \
     CREATE TABLE fixture.finding (id int PRIMARY KEY, detail jsonb, note text); \
     SELECT evidence.enable_history('fixture.finding'::regclass);";
/// `$1` reads `$2`; `$1` holds a write right on `$2` or on one of its partitions.
const RIGHTS: &str = "SELECT has_table_privilege($1, $2::regclass, 'SELECT'), \
     (SELECT bool_or(has_table_privilege($1, t.oid, 'INSERT, UPDATE, DELETE, TRUNCATE, REFERENCES, TRIGGER')) \
        FROM (SELECT $2::regclass::oid UNION ALL \
              SELECT inhrelid FROM pg_inherits WHERE inhparent = $2::regclass) AS t (oid))";

async fn evidence_table(store: &Store) -> TestResult<PgConnection> {
    let mut owner = store.database.owner().await?;
    raw_sql(TABLE).execute(&mut owner).await?;
    Ok(owner)
}

/// (reads the history table, holds a write right on it or on a partition) for `role`.
async fn rights(sql: &mut PgConnection, role: &str) -> sqlx::Result<(bool, bool)> {
    query_as(RIGHTS)
        .bind(role)
        .bind(HISTORY)
        .fetch_one(sql)
        .await
}

#[sqlx::test(migrations = false)]
async fn a_closed_version_keeps_its_types_and_a_missing_column_fails_loudly(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "copy").await?;
    let mut owner = evidence_table(&store).await?;

    // JSON null and SQL NULL are different values: each closed version keeps its own.
    query("INSERT INTO fixture.finding (id, detail, note) VALUES (1, 'null'::jsonb, NULL)")
        .execute(&mut owner)
        .await?;
    query("UPDATE fixture.finding SET detail = NULL, note = 'second' WHERE id = 1")
        .execute(&mut owner)
        .await?;
    query("UPDATE fixture.finding SET detail = '{\"a\": null}', note = 'third' WHERE id = 1")
        .execute(&mut owner)
        .await?;
    let closed: Vec<(Option<String>, Option<String>)> = query_as(
        "SELECT jsonb_typeof(detail), note FROM fixture.finding_history WHERE id = 1 ORDER BY valid_to",
    )
    .fetch_all(&mut owner)
    .await?;
    assert_eq!(
        closed,
        [
            (Some("null".to_owned()), None),
            (None, Some("second".to_owned()))
        ],
        "the first version holds JSON null, the second SQL NULL"
    );

    // A column that the history table lacks: the write fails, it does not drop the value.
    query("ALTER TABLE fixture.finding ADD COLUMN severity text")
        .execute(&mut owner)
        .await?;
    let change = "UPDATE fixture.finding SET note = 'fourth', severity = 'high' WHERE id = 1";
    assert_eq!(
        sqlstate(&mut owner, change).await?.as_deref(),
        Some("42703"),
        "`{change}` names the column that the history table lacks"
    );
    let kept: (String, i64) = query_as(
        "SELECT (SELECT note FROM fixture.finding WHERE id = 1), (SELECT count(*) FROM fixture.finding_history)",
    )
    .fetch_one(&mut owner)
    .await?;
    assert_eq!(
        kept,
        ("third".to_owned(), 2),
        "the row and its versions are as before"
    );

    // With the column in the history table too, the next change closes a version again.
    query("ALTER TABLE fixture.finding_history ADD COLUMN severity text")
        .execute(&mut owner)
        .await?;
    query(change).execute(&mut owner).await?;
    let versions: i64 = query_scalar("SELECT count(*) FROM fixture.finding_history")
        .fetch_one(&mut owner)
        .await?;
    assert_eq!(versions, 3);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn migrate_gives_the_application_login_only_reads_of_a_new_history_table(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "historygrant").await?;
    let mut owner = evidence_table(&store).await?;
    let app = &store.database.app;
    query(AssertSqlSafe(format!(
        r#"GRANT USAGE ON SCHEMA fixture TO "{app}""#
    )))
    .execute(&mut owner)
    .await?;
    let mut sql = store.sql().await?;
    assert_eq!(
        rights(&mut sql, app).await?,
        (false, false),
        "a new history table starts without rights for the application login"
    );

    // The next `armoury migrate` (every install and upgrade runs it) gives the read, and only that.
    let run = store
        .database
        .owner_settings(&store.settings.s3_endpoint)
        .migrate("30s", Duration::from_secs(120))?;
    assert_eq!(run.code, Some(0), "migrate:\n{}", run.output);
    assert_eq!(
        rights(&mut sql, app).await?,
        (true, false),
        "the application login reads the history table and cannot write it or a partition"
    );
    let versions: i64 = query_scalar("SELECT count(*) FROM fixture.finding_history")
        .fetch_one(&mut store.database.application().await?)
        .await?;
    assert_eq!(
        versions, 0,
        "the application login reads through the parent"
    );
    Ok(())
}
