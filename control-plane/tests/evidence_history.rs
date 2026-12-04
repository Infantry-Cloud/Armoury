//! Story 2.1 history tests (`test-db` step; AC 2, AC 5): the trigger of `evidence.enable_history`
//! closes each old version at the moment the new one starts, in the partition of the current
//! month, skips writes that change nothing, and lets a past state be rebuilt.

mod blackbox;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{Entry, append, fixture_table, month_start, set_clock},
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar};

const INSERT: &str = "INSERT INTO fixture.connection (id, name, endpoint) VALUES ($1, $2, $3)";
/// Every version of every row: the closed ones, then the current rows as versions without an end.
const VERSIONS: &str = "SELECT id, name, endpoint, valid_from, valid_to, tableoid::text || ctid::text AS ref \
        FROM fixture.connection_history \
     UNION ALL SELECT id, name, endpoint, valid_from, 'infinity', 'current' || ctid::text FROM fixture.connection";
/// The rows as one JSON array, from the relation `{rows}`.
const STATE: &str = "coalesce((SELECT jsonb_agg(jsonb_build_object('id', id, 'name', name, 'endpoint', endpoint) \
     ORDER BY id) FROM {rows}), '[]'::jsonb)";

async fn insert(sql: &mut PgConnection, id: i32, endpoint: &str) -> sqlx::Result<()> {
    query(INSERT)
        .bind(id)
        .bind(format!("connection-{id}"))
        .bind(endpoint)
        .execute(sql)
        .await?;
    Ok(())
}

async fn count(sql: &mut PgConnection, statement: String) -> sqlx::Result<i64> {
    query_scalar(AssertSqlSafe(statement)).fetch_one(sql).await
}

#[sqlx::test(migrations = false)]
async fn versions_never_overlap_across_a_month_boundary(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "overlap").await?;
    fixture_table(&store.database).await?;
    // A superuser session: it sets the test clock.
    let mut sql = store.sql().await?;
    let boundary = month_start(&mut sql, 1).await?;

    set_clock(&mut sql, &boundary, "-2 days").await?;
    for id in 1..=3 {
        insert(&mut sql, id, "https://v0.example").await?;
    }
    // Six changes of every row: three before the month boundary, one at it and two after it.
    let steps = [
        "-1 day",
        "-1 hour",
        "-1 second",
        "0 seconds",
        "1 second",
        "1 day",
    ];
    for (version, offset) in steps.iter().enumerate() {
        set_clock(&mut sql, &boundary, offset).await?;
        query("UPDATE fixture.connection SET endpoint = $1")
            .bind(format!("https://v{}.example", version + 1))
            .execute(&mut sql)
            .await?;
    }
    set_clock(&mut sql, &boundary, "2 days").await?;
    query("DELETE FROM fixture.connection WHERE id = 3")
        .execute(&mut sql)
        .await?;

    let all_closed = "SELECT count(*) FROM fixture.connection_history".to_owned();
    let closed = count(&mut sql, all_closed).await?;
    assert_eq!(
        closed, 19,
        "three rows changed six times, and one deleted row"
    );
    let overlaps = count(
        &mut sql,
        format!(
            "WITH versions AS ({VERSIONS}) SELECT count(*) FROM versions a JOIN versions b \
             ON a.id = b.id AND a.ref < b.ref \
             AND tstzrange(a.valid_from, a.valid_to) && tstzrange(b.valid_from, b.valid_to)"
        ),
    )
    .await?;
    assert_eq!(overlaps, 0, "no two versions of one row overlap");
    let gaps = count(
        &mut sql,
        format!(
            "WITH versions AS ({VERSIONS}), ordered AS (SELECT valid_to, \
             lead(valid_from) OVER (PARTITION BY id ORDER BY valid_from) AS next_from FROM versions) \
             SELECT count(*) FROM ordered WHERE next_from <> valid_to"
        ),
    )
    .await?;
    assert_eq!(
        gaps, 0,
        "a closed version ends at the moment the next one starts"
    );

    // Each version ends at the clock of the change that closed it, in the partition of that month.
    let (first_from, ends, before, after, months): (bool, Vec<bool>, i64, i64, i64) = query_as(
        "SELECT (SELECT min(valid_from) = $1::timestamptz - interval '2 days' FROM fixture.connection_history), \
                (SELECT array_agg(EXISTS (SELECT 1 FROM fixture.connection_history \
                    WHERE id = 1 AND valid_to = $1::timestamptz + step::interval) ORDER BY ordinality) \
                 FROM unnest($2::text[]) WITH ORDINALITY AS steps (step, ordinality)), \
                (SELECT count(*) FROM fixture.connection_history WHERE valid_to < $1::timestamptz), \
                (SELECT count(*) FROM fixture.connection_history WHERE valid_to >= $1::timestamptz), \
                (SELECT count(DISTINCT tableoid) FROM fixture.connection_history)",
    )
    .bind(&boundary)
    .bind(steps.map(str::to_owned).to_vec())
    .fetch_one(&mut sql)
    .await?;
    assert!(first_from, "the first version starts at the insert");
    assert_eq!(ends, [true; 6], "one version of row 1 ends at each change");
    assert_eq!(
        (before, after, months),
        (9, 10, 2),
        "versions closed before and after the boundary are in two month partitions"
    );
    let deleted = count(
        &mut sql,
        format!(
            "SELECT count(*) FROM fixture.connection_history WHERE id = 3 \
             AND endpoint = 'https://v6.example' AND valid_to = '{boundary}'::timestamptz + interval '2 days'"
        ),
    )
    .await?;
    assert_eq!(deleted, 1, "a delete closes the last version");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn closing_a_version_from_a_dropped_month_succeeds(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "dropped").await?;
    fixture_table(&store.database).await?;
    let mut sql = store.sql().await?;
    // The month two months back, with the partition that it had while it was the current month.
    let (old, old_end) = (
        month_start(&mut sql, -2).await?,
        month_start(&mut sql, -1).await?,
    );
    query(AssertSqlSafe(format!(
        "CREATE TABLE fixture.connection_history_old PARTITION OF fixture.connection_history \
         FOR VALUES FROM ('{old}') TO ('{old_end}')"
    )))
    .execute(&mut sql)
    .await?;

    set_clock(&mut sql, &old, "10 days").await?;
    insert(&mut sql, 1, "https://old.example").await?;
    insert(&mut sql, 2, "https://old.example").await?;
    set_clock(&mut sql, &old, "11 days").await?;
    query("UPDATE fixture.connection SET endpoint = 'https://closed-then.example' WHERE id = 2")
        .execute(&mut sql)
        .await?;
    let in_old_partition = "SELECT count(*) FROM fixture.connection_history_old".to_owned();
    let in_old = count(&mut sql, in_old_partition).await?;
    assert_eq!(
        in_old, 1,
        "a version that closed in the old month is in its partition"
    );

    // The test drops the old month itself, as the archive step of Story 9.7 will.
    query("DROP TABLE fixture.connection_history_old")
        .execute(&mut sql)
        .await?;

    // Row 1 still starts in the dropped month. The application login closes it now (real clock).
    query("UPDATE fixture.connection SET endpoint = 'https://closed-now.example' WHERE id = 1")
        .execute(&mut store.database.application().await?)
        .await?;
    let (versions, from_old_month, closed_now): (i64, bool, bool) = query_as(
        "SELECT count(*), coalesce(bool_and(valid_from = $1::timestamptz + interval '10 days'), false), \
                coalesce(bool_and(valid_to BETWEEN now() - interval '5 minutes' AND now() + interval '5 seconds'), false) \
         FROM fixture.connection_history WHERE id = 1 AND endpoint = 'https://old.example'",
    )
    .bind(&old)
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        versions, 1,
        "the insert into the history table succeeds without the old partition"
    );
    assert!(
        from_old_month,
        "the version keeps its start in the dropped month"
    );
    assert!(
        closed_now,
        "the version ends now, so it is in the current month"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn unchanged_write_creates_no_version(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "noop").await?;
    fixture_table(&store.database).await?;
    let mut app = store.database.application().await?;
    insert(&mut app, 1, "https://same.example").await?;
    let state = "SELECT (SELECT count(*) FROM fixture.connection_history), valid_from::text \
         FROM fixture.connection WHERE id = 1";
    let before: (i64, String) = query_as(state).fetch_one(&mut app).await?;
    assert_eq!(before.0, 0, "an insert closes no version");

    // Writes that set the values that the row already has.
    for statement in [
        "UPDATE fixture.connection SET name = name, endpoint = endpoint",
        "UPDATE fixture.connection SET endpoint = 'https://same.example' WHERE id = 1",
    ] {
        query(statement).execute(&mut app).await?;
        let after: (i64, String) = query_as(state).fetch_one(&mut app).await?;
        assert_eq!(
            after, before,
            "`{statement}` makes no version and keeps valid_from"
        );
    }

    // Control: a write that changes the row does make a version, and the row starts again.
    query("UPDATE fixture.connection SET endpoint = 'https://other.example' WHERE id = 1")
        .execute(&mut app)
        .await?;
    let after: (i64, String) = query_as(state).fetch_one(&mut app).await?;
    assert_eq!(after.0, 1, "a changed row closes one version");
    assert_ne!(after.1, before.1, "the new version has its own start");
    Ok(())
}

/// Appends a ledger entry that records the whole fixture table as it is now.
async fn record(sql: &mut PgConnection, label: &str) -> TestResult {
    let statement = format!(
        "SELECT {}::text",
        STATE.replace("{rows}", "fixture.connection")
    );
    let state: String = query_scalar(AssertSqlSafe(statement))
        .fetch_one(&mut *sql)
        .await?;
    let payload: Value = serde_json::from_str(&state)?;
    let entry = Entry {
        entry_type: "fixture.state",
        ..Entry::fact(label, payload)
    };
    append(sql, &entry).await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn state_at_t_is_rebuilt_from_history(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "rebuild").await?;
    fixture_table(&store.database).await?;
    let mut sql = store.sql().await?;
    let base = month_start(&mut sql, 1).await?;

    // Three recorded events, each followed by changes to the current rows.
    set_clock(&mut sql, &base, "1 hour").await?;
    insert(&mut sql, 1, "https://one.example").await?;
    insert(&mut sql, 2, "https://two.example").await?;
    record(&mut sql, "created").await?;
    set_clock(&mut sql, &base, "2 hours").await?;
    query("UPDATE fixture.connection SET endpoint = 'https://one-moved.example' WHERE id = 1")
        .execute(&mut sql)
        .await?;
    record(&mut sql, "moved").await?;
    set_clock(&mut sql, &base, "3 hours").await?;
    query("DELETE FROM fixture.connection WHERE id = 2")
        .execute(&mut sql)
        .await?;
    insert(&mut sql, 3, "https://three.example").await?;
    record(&mut sql, "replaced").await?;
    set_clock(&mut sql, &base, "4 hours").await?;
    query("UPDATE fixture.connection SET name = 'renamed', endpoint = 'https://last.example'")
        .execute(&mut sql)
        .await?;

    // The state at the time of each entry, from the versions that were valid then.
    let rebuilt = STATE.replace(
        "{rows}",
        "versions WHERE valid_from <= e.recorded_at AND e.recorded_at < valid_to",
    );
    let current = STATE.replace("{rows}", "fixture.connection");
    let events: Vec<(String, bool, bool)> = query_as(AssertSqlSafe(format!(
        "WITH versions AS ({VERSIONS}) \
         SELECT e.subject, e.payload = {rebuilt}, e.payload = {current} \
         FROM evidence.ledger e WHERE e.entry_type = 'fixture.state' ORDER BY e.seq"
    )))
    .fetch_all(&mut sql)
    .await?;
    let expected = ["created", "moved", "replaced"].map(|label| (label.to_owned(), true, false));
    assert_eq!(
        events, expected,
        "(event, the rebuilt state equals the recorded one, the current rows equal it)"
    );
    Ok(())
}
