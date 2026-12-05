//! Story 2.1 owner tests (`test-db` step; AC 1, AC 2): the owner login owns everything and the
//! application login nothing, and the triggers refuse changes even to the owner, which holds every
//! table right: it cannot change, delete or TRUNCATE evidence, also in a partition made by hand.

mod blackbox;

use blackbox::{
    TestResult,
    database::{Store, sqlstate},
    evidence::{Entry, append, fixture_table, month_start},
};
use serde_json::json;
use sqlx::{query, query_as, query_scalar};

/// The `evidence` functions that the application login may call: the append and the health reads.
const CALLABLE: [&str; 5] = [
    "evidence.append",
    "evidence.month_partitioned_tables",
    "evidence.month_start",
    "evidence.partition_covers",
    "evidence.partition_runway",
];
/// Every function of the `evidence` schema: signature, owner, SECURITY DEFINER, its settings,
/// EXECUTE for PUBLIC and EXECUTE for the role `$1`.
const FUNCTIONS: &str = "SELECT p.oid::regprocedure::text, pg_get_userbyid(p.proowner)::text, p.prosecdef, \
        coalesce(array_to_string(p.proconfig, ','), ''), \
        has_function_privilege('public', p.oid, 'EXECUTE'), has_function_privilege($1, p.oid, 'EXECUTE') \
     FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = 'evidence' ORDER BY 1";
/// The schemas, system schemas aside, in which the role `$1` may create objects.
const CREATABLE: &str = "SELECT nspname::text FROM pg_namespace \
     WHERE nspname NOT LIKE 'pg\\_%' AND nspname <> 'information_schema' \
     AND has_schema_privilege($1, oid, 'CREATE') ORDER BY 1";
/// Everything that the role `$1` owns.
const OWNED: &str = "SELECT 'schema ' || nspname FROM pg_namespace WHERE pg_get_userbyid(nspowner) = $1 \
     UNION ALL SELECT 'relation ' || oid::regclass::text FROM pg_class WHERE pg_get_userbyid(relowner) = $1 \
     UNION ALL SELECT 'function ' || oid::regprocedure::text FROM pg_proc WHERE pg_get_userbyid(proowner) = $1 \
     UNION ALL SELECT 'type ' || oid::regtype::text FROM pg_type WHERE pg_get_userbyid(typowner) = $1";

#[sqlx::test(migrations = false)]
async fn not_even_the_owner_changes_or_truncates_evidence(superuser: sqlx::PgPool) -> TestResult {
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
    // A month partition is a table with its own triggers: the guards hold there too.
    let entry_month: String = query_scalar("SELECT tableoid::regclass::text FROM evidence.ledger")
        .fetch_one(&mut owner)
        .await?;
    let version_month: String =
        query_scalar("SELECT tableoid::regclass::text FROM fixture.connection_history")
            .fetch_one(&mut owner)
            .await?;

    let mut statements: Vec<String> = [
        "UPDATE evidence.ledger SET actor = 'user:mallory'",
        "DELETE FROM evidence.ledger",
        "TRUNCATE evidence.ledger",
        "UPDATE fixture.connection_history SET endpoint = 'https://forged.example'",
        "DELETE FROM fixture.connection_history",
        "TRUNCATE fixture.connection_history",
        "TRUNCATE fixture.connection",
    ]
    .map(str::to_owned)
    .into();
    for (month, column) in [(&entry_month, "actor"), (&version_month, "endpoint")] {
        statements.extend([
            format!("UPDATE {month} SET {column} = 'forged'"),
            format!("DELETE FROM {month}"),
            format!("TRUNCATE {month}"),
        ]);
    }
    for statement in &statements {
        assert_eq!(
            sqlstate(&mut owner, statement).await?.as_deref(),
            Some("42501"),
            "`{statement}` must be refused to the owner"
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

#[sqlx::test(migrations = false)]
async fn the_upkeep_guards_a_partition_that_it_did_not_make(superuser: sqlx::PgPool) -> TestResult {
    let store = Store::create(&superuser, "by_hand").await?;
    fixture_table(&store.database).await?;
    let mut owner = store.database.owner().await?;
    let mut sql = store.sql().await?;
    // Months 6 and 7 ahead lie beyond the 3 months that the upkeep makes, so only these exist there.
    let (from, to) = (
        month_start(&mut sql, 6).await?,
        month_start(&mut sql, 7).await?,
    );
    for (parent, partition) in [
        ("evidence.ledger", "evidence.ledger_by_hand"),
        (
            "fixture.connection_history",
            "fixture.connection_history_by_hand",
        ),
    ] {
        let by_hand = format!(
            "CREATE TABLE {partition} PARTITION OF {parent} FOR VALUES FROM ('{from}') TO ('{to}')"
        );
        let truncate = format!("TRUNCATE {partition}");
        assert_eq!(sqlstate(&mut owner, &by_hand).await?, None, "{by_hand}");
        assert_eq!(
            sqlstate(&mut owner, &truncate).await?,
            None,
            "control: {partition} has no guard before the upkeep runs"
        );
    }
    query("SELECT evidence.ensure_partitions(3)")
        .execute(&mut owner)
        .await?;
    for partition in [
        "evidence.ledger_by_hand",
        "fixture.connection_history_by_hand",
    ] {
        assert_eq!(
            sqlstate(&mut owner, &format!("TRUNCATE {partition}"))
                .await?
                .as_deref(),
            Some("42501"),
            "the upkeep guards {partition}, which it did not make"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn application_login_owns_nothing(superuser: sqlx::PgPool) -> TestResult {
    let store = Store::create(&superuser, "owns").await?;
    fixture_table(&store.database).await?;
    let (owner, app) = (&store.database.owner, &store.database.app);
    let mut sql = store.sql().await?;

    let functions: Vec<(String, String, bool, String, bool, bool)> =
        query_as(FUNCTIONS).bind(app).fetch_all(&mut sql).await?;
    let definers: Vec<_> = functions.iter().filter(|function| function.2).collect();
    assert!(
        definers
            .iter()
            .any(|function| function.0.starts_with("evidence.append(")),
        "evidence.append is SECURITY DEFINER: {functions:?}"
    );
    for (signature, function_owner, ..) in &functions {
        assert_eq!(
            function_owner, owner,
            "{signature} belongs to the owner login"
        );
    }
    // A function that runs with the owner's rights is closed to PUBLIC and fixes its search path.
    for (signature, _, _, settings, public, _) in definers.iter().copied() {
        assert!(!public, "PUBLIC must not have EXECUTE on {signature}");
        assert!(
            settings.contains("search_path="),
            "{signature} sets search_path: {settings}"
        );
    }
    // Of the functions that run with the owner's rights, the application login may call one.
    let name = |function: &(String, String, bool, String, bool, bool)| {
        function.0.split('(').next().unwrap_or_default().to_owned()
    };
    let callable: Vec<String> = definers
        .iter()
        .filter(|function| function.5)
        .map(|function| name(function))
        .collect();
    assert_eq!(callable, ["evidence.append"]);
    // Every evidence function is closed to PUBLIC; `armoury migrate` opens the listed ones only.
    for (signature, .., public, _) in &functions {
        assert!(!public, "PUBLIC must not have EXECUTE on {signature}");
    }
    let granted: Vec<String> = functions
        .iter()
        .filter(|function| function.5)
        .map(name)
        .collect();
    assert_eq!(granted, CALLABLE, "what the application login may call");

    let creatable = |role: &str| query_scalar::<_, String>(CREATABLE).bind(role.to_owned());
    let owner_creates = creatable(owner).fetch_all(&mut sql).await?;
    assert!(
        owner_creates.iter().any(|schema| schema == "evidence"),
        "control: the query finds the owner's schemas: {owner_creates:?}"
    );
    assert_eq!(
        creatable(app).fetch_all(&mut sql).await?,
        Vec::<String>::new(),
        "the application login may create objects in no schema"
    );
    let owned: Vec<String> = query_scalar(OWNED).bind(app).fetch_all(&mut sql).await?;
    assert_eq!(
        owned,
        Vec::<String>::new(),
        "the application login owns nothing"
    );
    let schema_owner: String = query_scalar(
        "SELECT pg_get_userbyid(nspowner)::text FROM pg_namespace WHERE nspname = 'evidence'",
    )
    .fetch_one(&mut sql)
    .await?;
    assert_eq!(
        &schema_owner, owner,
        "the owner login owns the evidence schema"
    );
    Ok(())
}
