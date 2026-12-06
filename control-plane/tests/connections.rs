//! Story 2.2 connection tests (`test-db` step, served binary and a stub registry): a failing test
//! saves nothing, credentials stay out of answers, logs and plaintext columns, and every mode finds
//! its repositories.

mod blackbox;

use blackbox::{
    TestResult, assert_log_holds_none,
    connections::{CONNECTIONS, TEST, basic, body},
    database::Store,
    registry_stub::{Auth, RegistryStub, digest},
    secret,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query_scalar};

/// Rows of `table`, in their text form, that contain `value`.
async fn rows_holding(sql: &mut PgConnection, table: &str, value: &str) -> TestResult<i64> {
    let statement =
        format!("SELECT count(*) FROM {table} AS stored WHERE stored::text LIKE '%' || $1 || '%'");
    Ok(query_scalar(AssertSqlSafe(statement))
        .bind(value)
        .fetch_one(sql)
        .await?)
}

async fn count(sql: &mut PgConnection, statement: &str) -> TestResult<i64> {
    Ok(query_scalar(AssertSqlSafe(statement.to_owned()))
        .fetch_one(sql)
        .await?)
}

#[sqlx::test(migrations = false)]
async fn a_failing_test_saves_nothing(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "conntest").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);

    let wrong = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &secret()),
    );
    let response = server.json_call(&admin, "POST", CONNECTIONS, &wrong)?;
    assert_eq!(response.status, 422, "{}", response.body);
    let answer = response.json()?;
    assert_eq!(answer["error"]["code"], "connection_test_failed");
    assert_eq!(answer["error"]["details"]["test"]["ok"], false);
    assert_eq!(answer["error"]["details"]["test"]["code"], "unauthorized");

    // An address that accepts no connection is unreachable.
    let closed = format!("http://127.0.0.1:{}", blackbox::closed_port()?);
    let response = server.json_call(
        &admin,
        "POST",
        CONNECTIONS,
        &body(&closed, "anonymous", "catalog", &[], Value::Null),
    )?;
    assert_eq!(response.status, 422, "{}", response.body);
    assert_eq!(
        response.json()?["error"]["details"]["test"]["code"],
        "unreachable"
    );

    // The test endpoint answers 200 with the same result and saves nothing either.
    let response = server.json_call(&admin, "POST", TEST, &wrong)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.json()?["code"], "unauthorized");

    let mut sql = store.sql().await?;
    for (statement, what) in [
        ("SELECT count(*) FROM inventory.connections", "connections"),
        (
            "SELECT count(*) FROM inventory.connection_credentials",
            "credentials",
        ),
        (
            "SELECT count(*) FROM river.river_job WHERE kind <> 'inventory.reenumerate'",
            "jobs other than the leader's re-enumeration",
        ),
        (
            "SELECT count(*) FROM evidence.ledger WHERE entry_type LIKE 'connection.%'",
            "ledger entries",
        ),
    ] {
        assert_eq!(count(&mut sql, statement).await?, 0, "{what}");
    }

    // The right password passes, so the refusal above was the test's, not the stub's.
    let right = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    server.create_connection(&admin, &right)?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn credentials_never_reach_responses_logs_or_plaintext_columns(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "connsecret").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Bearer, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);

    let created = server.json_call(
        &admin,
        "POST",
        CONNECTIONS,
        &body(
            &registry.url(),
            "basic",
            "catalog",
            &[],
            basic("reader", &password),
        ),
    )?;
    assert_eq!(created.status, 201, "{}", created.body);
    let id = created.json()?["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    server.wait_for_status(&admin, &id, "ok")?;
    // An edit with credentials (sealed again under a new data key), and one that keeps them.
    let response = server.json_call(
        &admin,
        "PUT",
        &format!("{CONNECTIONS}/{id}"),
        &body(
            &registry.url(),
            "basic",
            "catalog",
            &[],
            basic("reader", &password),
        ),
    )?;
    assert_eq!(response.status, 200, "{}", response.body);
    let kept = server.json_call(
        &admin,
        "PUT",
        &format!("{CONNECTIONS}/{id}"),
        &body(&registry.url(), "basic", "catalog", &[], Value::Null),
    )?;
    assert_eq!(
        kept.status, 200,
        "omitted credentials keep the stored ones: {}",
        kept.body
    );
    let listed = server.json_call(&admin, "GET", CONNECTIONS, &Value::Null)?;
    for answer in [&created, &response, &kept, &listed] {
        assert!(
            !answer.body.contains(&password),
            "an answer holds the password"
        );
        assert!(
            !answer.body.contains("credentials"),
            "an answer has a credentials field: {}",
            answer.body
        );
    }
    server.wait_for_status(&admin, &id, "ok")?;
    assert_log_holds_none(&server, &[&password], "connection flow");

    let mut sql = store.sql().await?;
    for table in [
        "inventory.connections",
        "inventory.connections_history",
        "inventory.connection_credentials",
        "inventory.enumeration_progress",
        "inventory.artifacts",
        "evidence.ledger",
        "river.river_job",
    ] {
        assert_eq!(
            rows_holding(&mut sql, table, &password).await?,
            0,
            "{table} holds the password"
        );
    }
    let ciphertexts: Vec<Vec<u8>> =
        query_scalar("SELECT ciphertext || wrapped_key FROM inventory.connection_credentials")
            .fetch_all(&mut sql)
            .await?;
    assert_eq!(ciphertexts.len(), 1, "one sealed credential");
    assert!(
        !ciphertexts[0]
            .windows(password.len())
            .any(|window| window == password.as_bytes()),
        "the stored credential is ciphertext"
    );
    assert_eq!(
        rows_holding(&mut sql, "inventory.connections", "reader").await?,
        0,
        "the user name is sealed too"
    );
    // Control: the search finds a value that a row does hold.
    assert_eq!(
        rows_holding(&mut sql, "inventory.connections", &registry.url()).await?,
        1
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn each_discovery_mode_finds_its_repositories(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "connmodes").await?;
    let registry = RegistryStub::anonymous()?;
    registry.repository("team/app", &[("1", digest('a'))]);
    registry.repository("team/api", &[("1", digest('b'))]);
    registry.repository("other/web", &[("1", digest('c'))]);
    registry.repository("acme/hub", &[("1", digest('d'))]);
    // The Docker Hub listing and its registry are the stub; the connection URL names Docker Hub.
    store.settings.serve_env = vec![
        ("ARMOURY_TEST_DOCKER_HUB_URL", Some(registry.url())),
        ("ARMOURY_TEST_PROVIDER_REGISTRY_URL", Some(registry.url())),
    ];
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;

    let mut sql = store.sql().await?;
    for (body, expected) in [
        (
            body(&registry.url(), "anonymous", "catalog", &[], Value::Null),
            vec!["acme/hub", "other/web", "team/api", "team/app"],
        ),
        (
            body(
                &registry.url(),
                "anonymous",
                "repository_list",
                &["team/", "other/web"],
                Value::Null,
            ),
            vec!["other/web", "team/api", "team/app"],
        ),
        (
            body(
                "https://docker.io/acme",
                "anonymous",
                "provider",
                &[],
                Value::Null,
            ),
            vec!["acme/hub"],
        ),
    ] {
        let mode = body["discovery_mode"].clone();
        let id = server.create_connection(&admin, &body)?;
        let connection = server.wait_for_status(&admin, &id, "ok")?;
        assert_eq!(
            connection["images_found"],
            json!(expected.len()),
            "{mode}: {connection}"
        );
        let found: Vec<String> = query_scalar(
            "SELECT repository FROM inventory.artifacts WHERE connection_id = $1::uuid ORDER BY repository",
        )
        .bind(&id)
        .fetch_all(&mut sql)
        .await?;
        assert_eq!(found, expected, "{mode}");
    }
    let provider = server
        .json_call(&admin, "GET", CONNECTIONS, &Value::Null)?
        .json()?;
    assert_eq!(provider["items"][2]["provider"], "docker_hub");
    assert_eq!(provider["page"]["total"], 3);

    // Paging: two items and a cursor, then the third without one; a foreign cursor is refused.
    let first = server
        .json_call(
            &admin,
            "GET",
            &format!("{CONNECTIONS}?limit=2"),
            &Value::Null,
        )?
        .json()?;
    assert_eq!(first["items"].as_array().map(Vec::len), Some(2), "{first}");
    let cursor = first["page"]["next_cursor"].as_str().unwrap_or_default();
    let second = server
        .json_call(
            &admin,
            "GET",
            &format!("{CONNECTIONS}?limit=2&cursor={cursor}"),
            &Value::Null,
        )?
        .json()?;
    assert_eq!(
        second["items"].as_array().map(Vec::len),
        Some(1),
        "{second}"
    );
    assert_eq!(second["items"][0]["id"], provider["items"][2]["id"]);
    assert!(second["page"]["next_cursor"].is_null(), "{second}");
    let foreign = server.json_call(
        &admin,
        "GET",
        &format!("{CONNECTIONS}?cursor=x"),
        &Value::Null,
    )?;
    assert_eq!(foreign.status, 400, "{}", foreign.body);
    assert_eq!(foreign.error()?.0, "invalid_request");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn stored_credentials_go_only_to_their_registry(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "connorigin").await?;
    let server = store.settings.serve()?;
    let admin = store.session_for("admin").await?;
    let password = secret();
    let registry = RegistryStub::start(Auth::Basic, "reader", &password)?;
    registry.repository("team/app", &[("1", digest('a'))]);
    let id = server.create_connection(
        &admin,
        &body(
            &registry.url(),
            "basic",
            "catalog",
            &[],
            basic("reader", &password),
        ),
    )?;
    // Another address (port) without credentials: refused before any request reaches it.
    let elsewhere = RegistryStub::start(Auth::Basic, "reader", &secret())?;
    let moved = body(&elsewhere.url(), "basic", "catalog", &[], Value::Null);
    for (method, path) in [
        ("PUT", format!("{CONNECTIONS}/{id}")),
        ("POST", format!("{TEST}?connection_id={id}")),
    ] {
        let response = server.json_call(&admin, method, &path, &moved)?;
        assert_eq!(response.status, 400, "{method}: {}", response.body);
        let (code, message) = response.error()?;
        assert_eq!(code, "invalid_request");
        assert!(message.contains("new credentials"), "{message}");
    }
    assert_eq!(
        elsewhere.requests(),
        Vec::<String>::new(),
        "the other address saw nothing"
    );
    // The same address keeps the stored credentials.
    let same = body(&registry.url(), "basic", "catalog", &[], Value::Null);
    let response =
        server.json_call(&admin, "POST", &format!("{TEST}?connection_id={id}"), &same)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.json()?["ok"], true, "{}", response.body);
    Ok(())
}
