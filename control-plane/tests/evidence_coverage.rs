//! Story 2.1 coverage tests (`test-db` step; AC 4, AC 6): every table has history or a
//! "not evidence" marker, and no credential of a real connection reaches the ledger or history.
//! Story 3.1 (AC 6): no enrollment token or token hash reaches them either.

mod blackbox;

use blackbox::{
    TestResult,
    agent_identity::AgentKey,
    assert_log_holds_none,
    clusters::Plane,
    connections::{CONNECTIONS, basic, body},
    database::Store,
    evidence::{Entry, LEDGER, append},
    registry_stub::{Auth, RegistryStub, digest},
    secret,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_scalar, raw_sql};

/// The history table of the first real connection type (Story 2.2).
const CONNECTIONS_HISTORY: &str = "inventory.connections_history";

/// The history table of the clusters (Story 3.1).
const CLUSTERS_HISTORY: &str = "agentgw.clusters_history";

/// Application tables: not a partition, not a system schema, not a member of an extension.
const TABLES: &str = "SELECT c.oid, c.relnamespace, c.relname, c.relkind, \
        format('%I.%I', n.nspname, c.relname) AS name, \
        coalesce(obj_description(c.oid, 'pg_class'), '') ILIKE '%not evidence%' AS marked \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE c.relkind IN ('r', 'p') AND NOT c.relispartition \
       AND n.nspname NOT IN ('information_schema', 'ag_catalog') AND n.nspname NOT LIKE 'pg\\_%' \
       AND NOT EXISTS (SELECT 1 FROM pg_depend d WHERE d.classid = 'pg_class'::regclass \
            AND d.objid = c.oid AND d.deptype = 'e')";
/// The coverage rule (rule 2): a table is covered when it is the ledger, is marked, is a history
/// table, or has a history table and the enabled history trigger. The query gives the others.
const UNCOVERED: &str = "SELECT t.name FROM tables t \
     WHERE NOT t.marked AND t.name <> 'evidence.ledger' \
       AND NOT (t.relkind = 'p' AND EXISTS (SELECT 1 FROM tables base \
            WHERE base.relnamespace = t.relnamespace AND base.relname || '_history' = t.relname)) \
       AND NOT (EXISTS (SELECT 1 FROM tables history WHERE history.relkind = 'p' \
            AND history.relnamespace = t.relnamespace AND history.relname = t.relname || '_history') \
            AND EXISTS (SELECT 1 FROM pg_trigger g WHERE g.tgrelid = t.oid AND g.tgenabled <> 'D' \
                AND g.tgfoid = 'evidence.write_history'::regproc)) \
     ORDER BY t.name";

async fn names(sql: &mut PgConnection, select: &str) -> sqlx::Result<Vec<String>> {
    query_scalar(AssertSqlSafe(format!("WITH tables AS ({TABLES}) {select}")))
        .fetch_all(sql)
        .await
}

#[sqlx::test(migrations = false)]
async fn every_table_has_history_or_a_not_evidence_marker(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "coverage").await?;
    let mut sql = store.sql().await?;
    let mut owner = store.database.owner().await?;
    let none = Vec::<String>::new();

    let all = names(&mut sql, "SELECT name FROM tables ORDER BY name").await?;
    assert!(
        all.iter().any(|name| name == LEDGER),
        "the check sees the ledger: {all:?}"
    );
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        none,
        "tables with neither a history table nor a `not evidence` marker"
    );

    // The operational tables that exist before this story carry the marker.
    let marked = names(
        &mut sql,
        "SELECT name FROM tables WHERE marked ORDER BY name",
    )
    .await?;
    for table in [
        "public.sessions",
        "public.user_preferences",
        "public._sqlx_migrations",
        "inventory.connection_credentials",
        "inventory.enumeration_progress",
        "agentgw.enrollment_tokens",
        "agentgw.authority",
        "river.river_job",
        "river.river_migration",
        "armoury._ag_label_vertex",
        "armoury._ag_label_edge",
    ] {
        assert!(
            marked.iter().any(|name| name == table),
            "{table} is marked `not evidence`: {marked:?}"
        );
    }
    let unmarked_queue = names(
        &mut sql,
        "SELECT name FROM tables WHERE name LIKE 'river.%' AND NOT marked",
    )
    .await?;
    assert_eq!(
        unmarked_queue, none,
        "every River queue table is marked `not evidence`"
    );

    // The check can fail: it reports a new table until that table has a marker or history.
    raw_sql(
        "CREATE TABLE public.coverage_marker (id int PRIMARY KEY, note text); \
         CREATE TABLE public.coverage_history (id int PRIMARY KEY, note text);",
    )
    .execute(&mut owner)
    .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history", "public.coverage_marker"]
    );
    query(
        "COMMENT ON TABLE public.coverage_marker IS 'Coverage probe: operational, not evidence.'",
    )
    .execute(&mut owner)
    .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history"]
    );
    query("SELECT evidence.enable_history('public.coverage_history'::regclass)")
        .execute(&mut owner)
        .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        none,
        "enable_history covers the table and its history table"
    );
    // A history table alone does not cover: the trigger that writes it must be on.
    query("ALTER TABLE public.coverage_history DISABLE TRIGGER history")
        .execute(&mut owner)
        .await?;
    assert_eq!(
        names(&mut sql, UNCOVERED).await?,
        ["public.coverage_history"]
    );
    Ok(())
}

/// The ledger and every history table that holds `value` in the text of a row.
async fn evidence_holding(sql: &mut PgConnection, value: &str) -> TestResult<Vec<String>> {
    let tables = names(
        sql,
        "SELECT name FROM tables WHERE relkind = 'p' \
         AND (name = 'evidence.ledger' OR relname LIKE '%\\_history') ORDER BY name",
    )
    .await?;
    for searched in [LEDGER, CONNECTIONS_HISTORY, "inventory.artifacts_history"] {
        assert!(
            tables.iter().any(|name| name == searched),
            "the search reads {searched}: {tables:?}"
        );
    }
    let mut holding = Vec::new();
    for table in tables {
        // The name is `format('%I.%I')` text; the value is hexadecimal, so LIKE reads it literally.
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

#[sqlx::test(migrations = false)]
async fn no_credential_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "secrets").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let (first, rotated) = (secret(), secret());
    let registry = RegistryStub::start(Auth::Basic, "reader", &first)?;
    registry.repository("team/app", &[("1", digest('a'))]);

    // A real connection is made, enumerated, given new credentials, changed and deleted (DW-74).
    let saved = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &first),
    );
    let id = server.create_connection(&admin, &saved)?;
    server.wait_for_status(&admin, &id, "ok")?;
    let path = format!("{CONNECTIONS}/{id}");
    let response = server.json_call(&admin, "PUT", &path, &saved)?;
    assert_eq!(response.status, 200, "{}", response.body);
    server.wait_for_status(&admin, &id, "ok")?;
    registry.set_password(&rotated);
    let changed = body(
        &registry.url(),
        "basic",
        "repository_list",
        &["team/app"],
        basic("reader", &rotated),
    );
    let response = server.json_call(&admin, "PUT", &path, &changed)?;
    assert_eq!(response.status, 200, "{}", response.body);
    server.wait_for_status(&admin, &id, "ok")?;
    let response = server.json_call(&admin, "DELETE", &path, &Value::Null)?;
    assert_eq!(response.status, 204, "{}", response.body);

    let mut sql = store.sql().await?;
    let kept: Vec<Option<String>> =
        query_scalar("SELECT connection_id::text FROM inventory.artifacts")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(kept, [None], "the artifact stays, without its connection");
    for credential in [&first, &rotated] {
        assert_eq!(
            evidence_holding(&mut sql, credential).await?,
            Vec::<String>::new(),
            "a credential is in the ledger or in history"
        );
    }
    let entries: Vec<String> = query_scalar("SELECT entry_type FROM evidence.ledger ORDER BY seq")
        .fetch_all(&mut sql)
        .await?;
    for entry_type in [
        "connection.created",
        "connection.updated",
        "artifact.discovered",
        "connection.deleted",
    ] {
        assert!(
            entries.iter().any(|entry| entry == entry_type),
            "{entry_type} in {entries:?}"
        );
    }

    // Control: the search finds a secret that an evidence row or an entry does hold.
    let planted = secret();
    let mut app = store.database.application().await?;
    query(
        "INSERT INTO inventory.connections (id, url, auth_type, discovery_mode, created_by) \
         VALUES ('00000000-0000-7000-8000-000000000002', $1, 'anonymous', 'catalog', 'test')",
    )
    .bind(format!("https://user:{planted}@registry.example"))
    .execute(&mut app)
    .await?;
    query("UPDATE inventory.connections SET url = 'https://clean.example' WHERE id = '00000000-0000-7000-8000-000000000002'")
        .execute(&mut app)
        .await?;
    append(
        &mut app,
        &Entry::fact("connection:2", json!({ "secret": planted })),
    )
    .await?;
    assert_eq!(
        evidence_holding(&mut sql, &planted).await?,
        [LEDGER, CONNECTIONS_HISTORY]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn no_cluster_secret_reaches_ledger_or_history(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "clustersecrets", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);

    // Every event of a cluster: created, enrolled, renewed, a second token, enrolled again, revoked.
    let created = server.create_cluster(admin, "prod-eu-west")?;
    let agent = plane.enrol(&created).await?;
    let csr = AgentKey::generate()?.csr()?;
    let renewal = plane.port.renew(&agent.trust, agent.identity(), &csr);
    renewal.await?.identity()?;
    let second = server.new_token(admin, &created.id)?;
    plane.enrol(&second).await?;
    let unused = server.new_token(admin, &created.id)?;
    let response = server.revoke_cluster(admin, &created.id)?;
    assert_eq!(response.status, 200, "{}", response.body);

    let mut sql = plane.store.sql().await?;
    let history = names(
        &mut sql,
        "SELECT name FROM tables WHERE relkind = 'p' AND name = 'agentgw.clusters_history'",
    )
    .await?;
    assert_eq!(history, [CLUSTERS_HISTORY], "the search reads it");
    let entries: Vec<String> = query_scalar("SELECT entry_type FROM evidence.ledger ORDER BY seq")
        .fetch_all(&mut sql)
        .await?;
    for entry_type in [
        "cluster.enrollment_created",
        "cluster.enrolled",
        "cluster.certificate_renewed",
        "cluster.revoked",
    ] {
        assert!(
            entries.iter().any(|entry| entry == entry_type),
            "{entry_type} in {entries:?}"
        );
    }
    // A used token and an unused one: neither the random part nor its hash is evidence.
    let mut secrets = Vec::new();
    for token in [&created.token, &second.token, &unused.token] {
        secrets.extend([
            token.random_text.clone(),
            hex::encode(&token.random),
            token.hash(),
        ]);
    }
    for secret in &secrets {
        assert_eq!(
            evidence_holding(&mut sql, secret).await?,
            Vec::<String>::new(),
            "a token or its hash is in the ledger or in history"
        );
    }
    let shown: Vec<&str> = secrets.iter().map(String::as_str).collect();
    assert_log_holds_none(server, &shown, "tokens and their hashes");

    // Control: the search finds a value that a cluster row and an entry do hold.
    let planted = secret();
    let mut app = plane.store.database.application().await?;
    query("UPDATE agentgw.clusters SET name = $1 WHERE id = $2::uuid")
        .bind(&planted)
        .bind(&created.id)
        .execute(&mut app)
        .await?;
    query("UPDATE agentgw.clusters SET name = 'renamed' WHERE id = $1::uuid")
        .bind(&created.id)
        .execute(&mut app)
        .await?;
    append(
        &mut app,
        &Entry::fact("cluster:2", json!({ "token": planted })),
    )
    .await?;
    assert_eq!(
        evidence_holding(&mut sql, &planted).await?,
        [CLUSTERS_HISTORY, LEDGER]
    );
    Ok(())
}
