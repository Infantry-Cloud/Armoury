//! Story 1.5 preferences tests (`test-db` step): defaults, saving per user, own row only, bad
//! bodies, no session and a failing store, through `GET`/`PUT /api/v1/me/preferences`.

use crate::blackbox::{ADMIN, Response, Server, TestResult, auth::COOKIE, database::Store};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, query, query_as};

const PREFERENCES: &str = "/api/v1/me/preferences";

fn get(server: &Server, cookie: &str) -> TestResult<Response> {
    server.with_session("GET", PREFERENCES, cookie)
}

fn put(server: &Server, cookie: &str, body: &str) -> TestResult<Response> {
    let cookie = format!("{COOKIE}={cookie}");
    server.send(
        "PUT",
        PREFERENCES,
        &[("Cookie", &cookie), ("Content-Type", "application/json")],
        body,
    )
}

/// The body of a 200 answer.
fn ok(response: &Response, what: &str) -> TestResult<Value> {
    assert_eq!(response.status, 200, "{what}: {}", response.body);
    response.json()
}

/// Every stored row as (user_id, theme, single_key_shortcuts), ordered by user.
async fn rows(store: &Store) -> TestResult<Vec<(String, String, bool)>> {
    Ok(query_as(
        "SELECT user_id, theme, single_key_shortcuts FROM public.user_preferences ORDER BY user_id",
    )
    .fetch_all(&mut store.sql().await?)
    .await?)
}

#[sqlx::test(migrations = false)]
async fn a_new_user_gets_light_and_a_saved_theme_follows_them_to_another_session(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "prefs").await?;
    let server = store.settings.serve()?;
    let password = store.settings.admin_password.clone();
    let first = server.session(ADMIN, &password)?;

    let defaults = ok(&get(&server, &first)?, "new user")?;
    assert_eq!(
        defaults,
        json!({"theme": "light", "single_key_shortcuts": true})
    );
    assert!(rows(&store).await?.is_empty(), "a read stores no row");

    let dark = json!({"theme": "dark", "single_key_shortcuts": true});
    let saved = ok(&put(&server, &first, &dark.to_string())?, "save")?;
    assert_eq!(saved, dark);

    // A second sign-in is another browser of the same user.
    let second = server.session(ADMIN, &password)?;
    assert_ne!(first, second);
    assert_eq!(ok(&get(&server, &second)?, "other session")?, dark);
    assert_eq!(
        rows(&store).await?,
        [("bootstrap-admin".to_owned(), "dark".to_owned(), true)],
        "the bootstrap admin row has the fixed user ID"
    );

    // PUT replaces both fields.
    let off = json!({"theme": "light", "single_key_shortcuts": false});
    assert_eq!(
        ok(&put(&server, &second, &off.to_string())?, "replace")?,
        off
    );
    assert_eq!(ok(&get(&server, &first)?, "after replace")?, off);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn every_role_changes_only_its_own_preferences(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "prefsroles").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let analyst = store.session_for("analyst").await?;
    let admin = store.session_for("admin").await?;

    let dark = json!({"theme": "dark", "single_key_shortcuts": false});
    assert_eq!(
        ok(&put(&server, &auditor, &dark.to_string())?, "auditor")?,
        dark
    );
    let light = json!({"theme": "light", "single_key_shortcuts": true});
    assert_eq!(ok(&get(&server, &analyst)?, "analyst before")?, light);
    assert_eq!(ok(&get(&server, &admin)?, "admin before")?, light);

    let analyst_body = json!({"theme": "dark", "single_key_shortcuts": true});
    ok(
        &put(&server, &analyst, &analyst_body.to_string())?,
        "analyst",
    )?;
    assert_eq!(ok(&get(&server, &auditor)?, "auditor after")?, dark);
    assert_eq!(
        rows(&store).await?,
        [
            ("test#analyst".to_owned(), "dark".to_owned(), true),
            ("test#auditor".to_owned(), "dark".to_owned(), false),
        ]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_bad_body_or_no_session_changes_nothing(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "prefsbad").await?;
    let server = store.settings.serve()?;
    let cookie = store.session_for("analyst").await?;
    let saved = json!({"theme": "dark", "single_key_shortcuts": true});
    ok(&put(&server, &cookie, &saved.to_string())?, "save")?;
    let before = rows(&store).await?;

    for (body, what) in [
        (
            r#"{"theme":"sepia","single_key_shortcuts":true}"#,
            "unknown theme",
        ),
        (r#"{"theme":"light"}"#, "missing switch"),
        (r#"{"single_key_shortcuts":false}"#, "missing theme"),
        (
            r#"{"theme":"light","single_key_shortcuts":"no"}"#,
            "wrong type",
        ),
        ("not json", "not JSON"),
    ] {
        let response = put(&server, &cookie, body)?;
        assert_eq!(response.status, 400, "{what}: {}", response.body);
        assert_eq!(response.error()?.0, "invalid_request", "{what}");
    }

    server
        .get(PREFERENCES)?
        .assert_unauthenticated("GET without a session")?;
    server
        .send(
            "PUT",
            PREFERENCES,
            &[("Content-Type", "application/json")],
            r#"{"theme":"light","single_key_shortcuts":true}"#,
        )?
        .assert_unauthenticated("PUT without a session")?;
    assert_eq!(rows(&store).await?, before, "no row changed");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_failing_store_answers_500_and_logs_no_session_id(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "prefsdown").await?;
    let server = store.settings.serve()?;
    let cookie = store.session_for("auditor").await?;
    // Sessions still work, so only the preferences store fails.
    let revoke = format!(
        r#"REVOKE ALL ON public.user_preferences FROM "{}""#,
        store.database.app
    );
    query(AssertSqlSafe(revoke))
        .execute(&mut store.sql().await?)
        .await?;

    let body = json!({"theme": "dark", "single_key_shortcuts": true}).to_string();
    for (response, what) in [
        (get(&server, &cookie)?, "GET"),
        (put(&server, &cookie, &body)?, "PUT"),
    ] {
        assert_eq!(response.status, 500, "{what}: {}", response.body);
        assert_eq!(response.error()?.0, "internal", "{what}");
    }
    for message in ["reading preferences failed", "saving preferences failed"] {
        assert!(
            crate::blackbox::logged_line(&server, &[message, "test#auditor"])?,
            "{message:?} is logged:\n{}",
            server.log()
        );
    }
    crate::blackbox::assert_log_holds_none(&server, &[&cookie], "store down");
    Ok(())
}
