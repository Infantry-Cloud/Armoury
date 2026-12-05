//! Story 2.1 partition tests (`test-db` step; AC 1, AC 3): the ledger has one partition per month and
//! no default one, and `armoury maintain`, the command of the daily CronJob, creates the missing
//! month partitions of the ledger and of every history table.

mod blackbox;

use std::time::Duration;

use blackbox::{
    TestResult,
    database::Store,
    evidence::{
        Entry, FIXTURE_HISTORY, LEDGER, append, assert_one_chain, clear_of_month_change,
        drop_months, entries, fixture_table, months_covered, odd_partitions, partitions,
    },
};
use serde_json::json;
use sqlx::{Connection, PgPool, query, query_as, query_scalar};

const RUN_LIMIT: Duration = Duration::from_secs(120);
/// The partition key of the table `$1`: strategy, column, and whether there is no default partition.
const PARTITION_KEY: &str = "SELECT p.partstrat::text, a.attname::text, p.partdefid = 0 \
     FROM pg_partitioned_table p \
     JOIN pg_attribute a ON a.attrelid = p.partrelid AND a.attnum = p.partattrs[0] \
     WHERE p.partrelid = $1::regclass AND p.partnatts = 1";
const UPKEEP: &str = "SELECT evidence.ensure_partitions(3)";
/// Sessions of this database that wait for an advisory lock.
const LOCK_WAITERS: &str = "SELECT count(*) FROM pg_locks l JOIN pg_database d ON d.oid = l.database \
     WHERE l.locktype = 'advisory' AND NOT l.granted AND d.datname = current_database()";
/// No object store listens here: `maintain` must not need one.
const NO_OBJECT_STORE: &str = "http://127.0.0.1:9";

#[sqlx::test(migrations = false)]
async fn maintain_restores_partitions_three_months_ahead(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "maintain").await?;
    fixture_table(&store.database).await?;
    let mut sql = store.sql().await?;
    let owner = store.database.owner_settings(NO_OBJECT_STORE);

    // Remove every future partition; the current month stays.
    for table in [LEDGER, FIXTURE_HISTORY] {
        let covered = months_covered(&mut sql, table).await?;
        assert!(
            covered.starts_with(&[0, 1, 2, 3]),
            "{table} starts with three months ahead: {covered:?}"
        );
        let dropped = drop_months(&mut sql, table, 1).await?;
        assert!(dropped.len() >= 3, "{table}: dropped {dropped:?}");
        assert_eq!(months_covered(&mut sql, table).await?, [0], "{table}");
    }

    // The application login owns nothing, so it cannot do the maintenance.
    let as_app = store.settings.maintain(RUN_LIMIT)?;
    assert!(
        as_app.code.is_some_and(|code| code != 0),
        "maintain as the application login: exit {:?}:\n{}",
        as_app.code,
        as_app.output
    );
    assert_eq!(months_covered(&mut sql, LEDGER).await?, [0]);

    let run = owner.maintain(RUN_LIMIT)?;
    assert_eq!(run.code, Some(0), "maintain:\n{}", run.output);
    assert!(
        !run.output.contains(&owner.db_password),
        "the password is in the output:\n{}",
        run.output
    );
    let mut names = Vec::new();
    for table in [LEDGER, FIXTURE_HISTORY] {
        let covered = months_covered(&mut sql, table).await?;
        assert!(
            covered.starts_with(&[0, 1, 2, 3]),
            "{table} has three months ahead again: {covered:?}"
        );
        assert_eq!(
            odd_partitions(&mut sql, table).await?,
            Vec::<String>::new(),
            "{table}: every partition is one calendar month (UTC)"
        );
        names.push(partitions(&mut sql, table).await?);
    }

    // The next daily run finds nothing to do.
    let again = owner.maintain(RUN_LIMIT)?;
    assert_eq!(again.code, Some(0), "second maintain:\n{}", again.output);
    for (table, before) in [LEDGER, FIXTURE_HISTORY].into_iter().zip(names) {
        assert_eq!(partitions(&mut sql, table).await?, before, "{table}");
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn ledger_has_one_partition_per_month_and_a_missing_month_fails_loudly(
    superuser: PgPool,
) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "months").await?;
    let mut sql = store.sql().await?;

    let key: (String, String, bool) = query_as(PARTITION_KEY)
        .bind(LEDGER)
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(
        (key.0.as_str(), key.1.as_str()),
        ("r", "recorded_at"),
        "a range partition on the entry time"
    );
    assert!(key.2, "no default partition: it would hide a missing month");
    assert_eq!(
        odd_partitions(&mut sql, LEDGER).await?,
        Vec::<String>::new(),
        "every partition is one calendar month (UTC)"
    );
    let covered = months_covered(&mut sql, LEDGER).await?;
    assert!(
        covered.starts_with(&[0, 1, 2, 3]),
        "migrate leaves the current month and three months ahead: {covered:?}"
    );

    // Without the partition of the current month an append is an error, never a lost entry.
    let dropped = drop_months(&mut sql, LEDGER, 0).await?;
    assert!(dropped.len() >= 4, "dropped {dropped:?}");
    let mut app = store.database.application().await?;
    let lost = append(&mut app, &Entry::fact("month:missing", json!({}))).await;
    assert!(
        lost.is_err(),
        "an append without its month partition fails: {lost:?}"
    );
    assert_eq!(entries(&mut sql).await?, [], "no entry is stored elsewhere");

    // The owner makes the partitions again, and the chain starts.
    query("SELECT evidence.ensure_partitions(3)")
        .execute(&mut store.database.owner().await?)
        .await?;
    append(&mut app, &Entry::fact("month:restored", json!({}))).await?;
    let stored = entries(&mut sql).await?;
    assert_one_chain(&stored);
    assert_eq!(stored.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn overlapping_partition_upkeep_runs_one_after_the_other(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "upkeep").await?;
    let mut sql = store.sql().await?;
    let dropped = drop_months(&mut sql, LEDGER, 1).await?;

    // The first run (`armoury migrate`) has not committed when the second (the CronJob) starts.
    let mut first = store.database.owner().await?;
    let mut open = first.begin().await?;
    let created: i32 = query_scalar(UPKEEP).fetch_one(&mut *open).await?;
    assert!(
        usize::try_from(created)? >= dropped.len(),
        "created {created}"
    );
    let mut second = store.database.owner().await?;
    let waiting =
        tokio::spawn(async move { query_scalar::<_, i32>(UPKEEP).fetch_one(&mut second).await });
    // Without the upkeep lock the second run would not see the new partitions and would fail.
    let mut waiters = 0_i64;
    for _ in 0..200 {
        waiters = query_scalar(LOCK_WAITERS).fetch_one(&mut sql).await?;
        if waiters == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(waiters, 1, "the second run waits for the upkeep lock");
    open.commit().await?;
    assert_eq!(waiting.await??, 0, "the second run finds every partition");
    let covered = months_covered(&mut sql, LEDGER).await?;
    assert!(covered.starts_with(&[0, 1, 2, 3]), "{covered:?}");
    Ok(())
}
