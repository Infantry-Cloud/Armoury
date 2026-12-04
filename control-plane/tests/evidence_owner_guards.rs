//! Story 2.1 owner guard tests (`test-db` step; AC 1, AC 2): the triggers refuse changes even to the
//! owner login, which holds every table right: it cannot change, delete or TRUNCATE evidence.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{Entry, append, fixture_table},
};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool, query, query_as};

#[sqlx::test(migrations = false)]
async fn not_even_the_owner_changes_or_truncates_evidence(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "owner_guards").await?;
    fixture_table(&store.database).await?;
    let mut owner = store.database.owner().await?;
    append(
        &mut owner,
        &Entry::fact("connection:1", json!({"name": "registry"})),
    )
    .await?;
    query("INSERT INTO fixture.connection VALUES (1, 'registry', 'https://registry.example')")
        .execute(&mut owner)
        .await?;
    query("UPDATE fixture.connection SET endpoint = 'https://mirror.example' WHERE id = 1")
        .execute(&mut owner)
        .await?;

    for statement in [
        "UPDATE evidence.ledger SET actor = 'user:mallory'",
        "DELETE FROM evidence.ledger",
        "TRUNCATE evidence.ledger",
        "UPDATE fixture.connection_history SET endpoint = 'https://forged.example'",
        "DELETE FROM fixture.connection_history",
        "TRUNCATE fixture.connection_history",
        "TRUNCATE fixture.connection",
    ] {
        let result = query(AssertSqlSafe(statement.to_owned()))
            .execute(&mut owner)
            .await;
        let code = match &result {
            Err(sqlx::Error::Database(error)) => error.code().map(|code| code.into_owned()),
            _ => None,
        };
        assert_eq!(
            code.as_deref(),
            Some("42501"),
            "`{statement}` must be refused to the owner: {result:?}"
        );
    }

    let kept: (i64, i64, i64) = query_as(
        "SELECT (SELECT count(*) FROM evidence.ledger WHERE actor = 'system:test'), \
         (SELECT count(*) FROM fixture.connection_history WHERE endpoint = 'https://registry.example'), \
         (SELECT count(*) FROM fixture.connection)",
    )
    .fetch_one(&mut owner)
    .await?;
    assert_eq!(
        kept,
        (1, 1, 1),
        "the entry, the version and the row are unchanged"
    );
    Ok(())
}
