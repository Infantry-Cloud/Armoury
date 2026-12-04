//! Story 2.1 rights tests (`test-db` step; AC 1, AC 2): the application login appends and reads, but
//! cannot change, remove or back-date ledger entries and history versions. What it owns and may
//! call is in `evidence_owner_guards.rs`.

mod blackbox;

use blackbox::{
    TestResult,
    database::{Store, sqlstate},
    evidence::{
        Entry, FIXTURE_HISTORY, LEDGER, append, entries, fixture_table, month_start, partitions,
        set_clock,
    },
};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar};

/// Every table right that changes rows or attaches something to the table.
const WRITES: [&str; 6] = [
    "INSERT",
    "UPDATE",
    "DELETE",
    "TRUNCATE",
    "REFERENCES",
    "TRIGGER",
];

/// Runs `statement` as the application login and asserts SQLSTATE 42501 (insufficient privilege).
async fn assert_denied(app: &mut PgConnection, statement: &str) -> TestResult {
    assert_eq!(
        sqlstate(app, statement).await?.as_deref(),
        Some("42501"),
        "`{statement}` must be denied"
    );
    Ok(())
}

/// Asserts (in the catalogue) that `role` has no write privilege on `table` or on a partition of it.
async fn assert_no_write_privilege(
    sql: &mut PgConnection,
    role: &str,
    table: &str,
) -> TestResult<Vec<String>> {
    let parts = partitions(sql, table).await?;
    assert!(!parts.is_empty(), "{table} has partitions");
    for relation in parts.iter().map(String::as_str).chain([table]) {
        for privilege in WRITES {
            let held: bool = query_scalar("SELECT has_table_privilege($1, $2::regclass, $3)")
                .bind(role)
                .bind(relation)
                .bind(privilege)
                .fetch_one(&mut *sql)
                .await?;
            assert!(!held, "{role} must not have {privilege} on {relation}");
        }
        for privilege in ["INSERT", "UPDATE"] {
            let held: bool = query_scalar("SELECT has_any_column_privilege($1, $2::regclass, $3)")
                .bind(role)
                .bind(relation)
                .bind(privilege)
                .fetch_one(&mut *sql)
                .await?;
            assert!(
                !held,
                "{role} must not have {privilege} on a column of {relation}"
            );
        }
    }
    Ok(parts)
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_update_or_delete_ledger_rows(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "ledgerrights").await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;

    // What it may do: append through the function, and read.
    append(
        &mut app,
        &Entry::fact("rights:ledger", json!({"kept": true})),
    )
    .await?;
    let before = entries(&mut app).await?;
    assert_eq!(before.len(), 1, "the application login reads the ledger");

    for statement in [
        "UPDATE evidence.ledger SET actor = 'user:mallory'",
        "DELETE FROM evidence.ledger",
        "INSERT INTO evidence.ledger SELECT * FROM evidence.ledger",
        "TRUNCATE evidence.ledger",
    ] {
        assert_denied(&mut app, statement).await?;
    }
    // A partition is a table with its own rights: the same holds for the one that stores the entry.
    let parts = assert_no_write_privilege(&mut sql, &store.database.app, LEDGER).await?;
    let current: String = query_scalar("SELECT tableoid::regclass::text FROM evidence.ledger")
        .fetch_one(&mut sql)
        .await?;
    assert!(parts.contains(&current), "{current} is one of {parts:?}");
    for statement in [
        format!("UPDATE {current} SET actor = 'user:mallory'"),
        format!("DELETE FROM {current}"),
        format!("INSERT INTO {current} SELECT * FROM {current}"),
        format!("TRUNCATE {current}"),
    ] {
        assert_denied(&mut app, &statement).await?;
    }
    assert_eq!(
        entries(&mut sql).await?,
        before,
        "the entry is as it was appended"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_update_or_delete_history(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "historyrights").await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;

    // The application login changes a row; only the trigger writes the closed version.
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://registry.example')")
        .execute(&mut app)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://mirror.example' WHERE id = 1")
        .execute(&mut app)
        .await?;
    let versions = "SELECT count(*) FROM fixture.connection_history WHERE endpoint = 'https://registry.example'";
    let closed: i64 = query_scalar(versions).fetch_one(&mut app).await?;
    assert_eq!(
        closed, 1,
        "the trigger wrote the old version for the application login"
    );

    for statement in [
        "UPDATE fixture.connection_history SET endpoint = 'https://forged.example'",
        "DELETE FROM fixture.connection_history",
        "INSERT INTO fixture.connection_history SELECT * FROM fixture.connection_history",
        "TRUNCATE fixture.connection_history",
        "ALTER TABLE fixture.connection DISABLE TRIGGER ALL",
    ] {
        assert_denied(&mut app, statement).await?;
    }
    let parts = assert_no_write_privilege(&mut sql, &store.database.app, FIXTURE_HISTORY).await?;
    let current: String =
        query_scalar("SELECT tableoid::regclass::text FROM fixture.connection_history")
            .fetch_one(&mut sql)
            .await?;
    assert!(parts.contains(&current), "{current} is one of {parts:?}");
    assert_denied(&mut app, &format!("DELETE FROM {current}")).await?;
    assert_denied(
        &mut app,
        &format!("UPDATE {current} SET valid_to = valid_from"),
    )
    .await?;
    let closed: i64 = query_scalar(versions).fetch_one(&mut sql).await?;
    assert_eq!(closed, 1, "the version is as the trigger wrote it");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_cannot_back_date_an_entry_or_a_version(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "clock").await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    let mut sql = store.sql().await?;
    let recent = "BETWEEN now() - interval '5 minutes' AND now() + interval '5 seconds'";

    // The application login sets the test clock; the entry and the row still get the real time.
    query("SELECT set_config('armoury.clock', '2001-01-01 00:00:00+00', false)")
        .execute(&mut app)
        .await?;
    let entry = append(&mut app, &Entry::fact("clock:application", json!({}))).await?;
    let real_time: bool = query_scalar(AssertSqlSafe(format!(
        "SELECT recorded_at {recent} FROM evidence.ledger WHERE id = $1"
    )))
    .bind(entry)
    .fetch_one(&mut sql)
    .await?;
    assert!(
        real_time,
        "the application login cannot back-date a ledger entry"
    );

    // Control: the setting is the test clock, and a superuser session can set it.
    let next_month = month_start(&mut sql, 1).await?;
    set_clock(&mut sql, &next_month, "1 day").await?;
    let later = append(&mut sql, &Entry::fact("clock:superuser", json!({}))).await?;
    let at_clock: bool = query_scalar(
        "SELECT recorded_at = $1::timestamptz + interval '1 day' FROM evidence.ledger WHERE id = $2",
    )
    .bind(&next_month)
    .bind(later)
    .fetch_one(&mut sql)
    .await?;
    assert!(
        at_clock,
        "a superuser session sets the entry time with armoury.clock"
    );

    // Its own `valid_from` values do not count either: the write is refused or gets the real time.
    query("INSERT INTO fixture.connection (id, name, endpoint) VALUES (1, 'registry', 'https://one.example')")
        .execute(&mut app)
        .await?;
    // (statement, new rows of `fixture.connection` and new closed versions when it is not refused)
    let attempts = [
        (
            "INSERT INTO fixture.connection (id, name, endpoint, valid_from) VALUES (2, 'mirror', 'https://two.example', '2001-01-01 00:00:00+00')",
            (1, 0),
        ),
        (
            "UPDATE fixture.connection SET valid_from = '2001-01-01 00:00:00+00' WHERE id = 1",
            (0, 0),
        ),
        (
            "UPDATE fixture.connection SET endpoint = 'https://three.example', valid_from = '2001-01-01 00:00:00+00' WHERE id = 1",
            (0, 1),
        ),
    ];
    let counts = "SELECT (SELECT count(*) FROM fixture.connection), (SELECT count(*) FROM fixture.connection_history)";
    let mut expected: (i64, i64) = (1, 0);
    for (statement, written) in attempts {
        let refusal = sqlstate(&mut app, statement).await?;
        assert!(
            matches!(refusal.as_deref(), None | Some("42501")),
            "`{statement}` fails for another reason: {refusal:?}"
        );
        if refusal.is_none() {
            // The trigger took the write and set the time itself.
            expected = (expected.0 + written.0, expected.1 + written.1);
        }
        let stored: (i64, i64) = query_as(counts).fetch_one(&mut sql).await?;
        assert_eq!(
            stored, expected,
            "rows and closed versions after `{statement}`"
        );
    }
    let (current_real, closed_real): (bool, bool) = query_as(AssertSqlSafe(format!(
        "SELECT (SELECT coalesce(bool_and(valid_from {recent}), false) FROM fixture.connection), \
                (SELECT coalesce(bool_and(valid_from {recent} AND valid_to {recent}), true) FROM fixture.connection_history)"
    )))
    .fetch_one(&mut sql)
    .await?;
    assert!(
        current_real,
        "no current row starts in the past: valid_from is the database's, not the caller's"
    );
    assert!(closed_real, "no closed version starts or ends in the past");
    Ok(())
}
