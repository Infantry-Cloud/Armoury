//! Story 1.3 session store tests (`test-db` step): hashed rows, expiry, sign-out and restart.
//! They age a session in SQL (`last_seen_at`, `created_at`, `expires_at`) instead of waiting.

mod blackbox;

use std::time::Duration;

use blackbox::{
    ADMIN, Server, Settings, TestResult,
    auth::{CURRENT_SESSION, ME},
    becomes_true,
    database::{Database, Missing},
    s3_stub::S3Stub,
    secret,
};
use sqlx::{PgConnection, PgPool, query, query_as, query_scalar};

const RUN_LIMIT: Duration = Duration::from_secs(120);
const HOUR_IN_MINUTES: i32 = 60;
/// The row of the session whose cookie is `$1` (hex): only the SHA-256 of the random ID is stored.
const BY_COOKIE: &str = "id_hash = sha256(decode($1, 'hex'))";
/// The source address of every request in these tests, as the log field of an API request.
const PEER: &str = r#""address":"127.0.0.1""#;

/// A migrated database and the settings of a control plane that uses it.
struct Store {
    database: Database,
    _object_store: S3Stub,
    settings: Settings,
}

impl Store {
    async fn create(superuser: &PgPool, label: &str) -> TestResult<Self> {
        let database = Database::create(superuser, label, Missing::Nothing).await?;
        let object_store = S3Stub::start(true)?;
        let run = database
            .owner_settings(&object_store.endpoint())
            .migrate("30s", RUN_LIMIT)?;
        assert_eq!(run.code, Some(0), "migrate:\n{}", run.output);
        let settings = database.app_settings(&object_store.endpoint());
        Ok(Self {
            database,
            _object_store: object_store,
            settings,
        })
    }

    async fn sql(&self) -> TestResult<PgConnection> {
        self.database.superuser().await
    }
}

async fn count(db: &mut PgConnection, filter: &str, cookie: &str) -> TestResult<i64> {
    let sql = format!("SELECT count(*) FROM public.sessions s WHERE {filter}");
    Ok(query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(cookie)
        .fetch_one(db)
        .await?)
}

/// True when one log line holds every part; a line can appear a moment after its response.
fn logged_line(server: &Server, parts: &[&str]) -> TestResult<bool> {
    becomes_true(Duration::from_secs(5), || {
        Ok(server
            .log()
            .lines()
            .any(|line| parts.iter().all(|part| line.contains(part))))
    })
}

/// The stored hash of the session `cookie`, in hex.
async fn id_hash(db: &mut PgConnection, cookie: &str) -> TestResult<String> {
    let sql = format!("SELECT encode(id_hash, 'hex') FROM public.sessions WHERE {BY_COOKIE}");
    Ok(query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(cookie)
        .fetch_one(db)
        .await?)
}

/// Asserts that the log holds neither the cookie value nor the stored hash of a session.
fn assert_log_holds_no_session_id(server: &Server, cookie: &str, hash: &str) {
    let log = server.log().to_ascii_lowercase();
    assert!(!log.contains(cookie), "the log holds no cookie value");
    assert!(!log.contains(hash), "the log holds no session ID hash");
}

/// Runs `set` on the row of `cookie`; an error unless exactly that row changes.
async fn update(db: &mut PgConnection, cookie: &str, set: &str, minutes: i32) -> TestResult {
    let sql = format!("UPDATE public.sessions SET {set} WHERE {BY_COOKIE}");
    let changed = query(sqlx::AssertSqlSafe(sql))
        .bind(cookie)
        .bind(minutes)
        .execute(db)
        .await?
        .rows_affected();
    if changed != 1 {
        return Err(format!("{changed} session rows match the cookie").into());
    }
    Ok(())
}

/// The session was last used `minutes` ago.
async fn idle_for(db: &mut PgConnection, cookie: &str, minutes: i32) -> TestResult {
    update(
        db,
        cookie,
        "last_seen_at = now() - make_interval(mins => $2)",
        minutes,
    )
    .await
}

/// The session was created `minutes` ago and used just now.
async fn aged_by(db: &mut PgConnection, cookie: &str, minutes: i32) -> TestResult {
    let set = "created_at = created_at - make_interval(mins => $2), \
               expires_at = expires_at - make_interval(mins => $2), last_seen_at = now()";
    update(db, cookie, set, minutes).await
}

#[sqlx::test(migrations = false)]
async fn sign_in_issues_a_secure_cookie_and_stores_only_its_hash(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "signin").await?;
    let server = store.settings.serve()?;

    let response = server.sign_in(ADMIN, &store.settings.admin_password)?;
    assert_eq!(response.status, 201, "sign-in: {}", response.body);
    let session = response.json()?;
    assert_eq!(session["username"], ADMIN, "{session}");
    assert_eq!(session["role"], "admin", "{session}");
    let cookie = response.session_cookie()?;
    assert!(
        cookie.value.len() == 64 && cookie.value.bytes().all(|b| b.is_ascii_hexdigit()),
        "the cookie holds 32 random bytes in hex, got {} characters",
        cookie.value.len()
    );
    for attribute in [
        "httponly",
        "secure",
        "samesite=strict",
        "path=/",
        "max-age=86400",
    ] {
        assert!(
            cookie.has(attribute),
            "Set-Cookie has {attribute}: {:?}",
            cookie.attributes
        );
    }

    let mut db = store.sql().await?;
    let rows: i64 = query_scalar("SELECT count(*) FROM public.sessions")
        .fetch_one(&mut db)
        .await?;
    assert_eq!(rows, 1, "one row");
    assert_eq!(
        count(&mut db, BY_COOKIE, &cookie.value).await?,
        1,
        "the row is keyed by the SHA-256 of the session ID"
    );
    assert_eq!(
        count(
            &mut db,
            "position(lower($1) in lower(s::text)) > 0",
            &cookie.value
        )
        .await?,
        0,
        "no column holds the session ID"
    );
    let (username, role): (String, String) =
        query_as("SELECT username, role::text FROM public.sessions")
            .fetch_one(&mut db)
            .await?;
    assert_eq!((username.as_str(), role.as_str()), (ADMIN, "admin"));

    let me = server.with_session("GET", ME, &cookie.value)?;
    assert_eq!(me.status, 200, "GET /api/v1/me: {}", me.body);
    let user = me.json()?;
    assert_eq!(
        (user["username"].as_str(), user["role"].as_str()),
        (Some(ADMIN), Some("admin"))
    );

    // The log names the user, the source address and the outcome, never the session ID.
    assert!(
        logged_line(&server, &["signed in", r#""username":"admin""#, PEER])?,
        "the sign-in is logged with the username and the address:\n{}",
        server.log()
    );
    let hash = id_hash(&mut db, &cookie.value).await?;
    assert_log_holds_no_session_id(&server, &cookie.value, &hash);
    assert!(
        !server.log().contains(&store.settings.admin_password),
        "the log holds no password"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_successful_sign_in_resets_the_username_failures(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "reset").await?;
    let server = store.settings.serve()?;
    let password = &store.settings.admin_password;

    for round in ["before", "after"] {
        for attempt in 1..=4 {
            server.sign_in(ADMIN, &secret())?.assert_refused(
                401,
                "invalid_credentials",
                &format!("failure {attempt} {round} the reset"),
            )?;
        }
        let response = server.sign_in(ADMIN, password)?;
        assert_eq!(
            response.status, 201,
            "right password {round} the reset: {}",
            response.body
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn idle_and_old_sessions_get_401_at_the_default_limits(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "expiry").await?;
    let server = store.settings.serve()?;
    let password = &store.settings.admin_password;
    let (live, idle, old) = (
        server.session(ADMIN, password)?,
        server.session(ADMIN, password)?,
        server.session(ADMIN, password)?,
    );
    let mut db = store.sql().await?;

    // Just inside the 8 h idle timeout: the request runs and moves last_seen_at to now.
    idle_for(&mut db, &live, 8 * HOUR_IN_MINUTES - 1).await?;
    let me = server.with_session("GET", ME, &live)?;
    assert_eq!(me.status, 200, "idle 7 h 59 min: {}", me.body);
    let touched = count(
        &mut db,
        &format!("{BY_COOKIE} AND last_seen_at > now() - interval '1 minute'"),
        &live,
    )
    .await?;
    assert_eq!(touched, 1, "the request moved last_seen_at to now");

    idle_for(&mut db, &idle, 8 * HOUR_IN_MINUTES + 1).await?;
    server
        .with_session("GET", ME, &idle)?
        .assert_unauthenticated("idle 8 h 1 min")?;

    aged_by(&mut db, &old, 24 * HOUR_IN_MINUTES + 1).await?;
    server
        .with_session("GET", ME, &old)?
        .assert_unauthenticated("created 24 h 1 min ago")?;

    // The next sign-in removes the expired rows and keeps the live one.
    server.session(ADMIN, password)?;
    for (cookie, rows, what) in [(&live, 1, "live"), (&idle, 0, "idle"), (&old, 0, "old")] {
        assert_eq!(
            count(&mut db, BY_COOKIE, cookie).await?,
            rows,
            "{what} row after a sign-in"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_session_limits_follow_their_settings(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "limits").await?;
    store.settings.serve_env = vec![
        ("ARMOURY_SESSION_IDLE_TIMEOUT", Some("1h".to_owned())),
        ("ARMOURY_SESSION_MAX_LIFETIME", Some("2h".to_owned())),
    ];
    let server = store.settings.serve()?;
    let password = &store.settings.admin_password;

    let response = server.sign_in(ADMIN, password)?;
    assert_eq!(response.status, 201, "sign-in: {}", response.body);
    let live = response.session_cookie()?;
    assert!(
        live.has("max-age=7200"),
        "Max-Age is the maximum lifetime: {:?}",
        live.attributes
    );
    let (idle, old) = (
        server.session(ADMIN, password)?,
        server.session(ADMIN, password)?,
    );
    let mut db = store.sql().await?;

    idle_for(&mut db, &live.value, HOUR_IN_MINUTES - 1).await?;
    let me = server.with_session("GET", ME, &live.value)?;
    assert_eq!(me.status, 200, "idle 59 min of 1 h: {}", me.body);
    idle_for(&mut db, &idle, HOUR_IN_MINUTES + 1).await?;
    server
        .with_session("GET", ME, &idle)?
        .assert_unauthenticated("idle 61 min of 1 h")?;
    aged_by(&mut db, &old, 2 * HOUR_IN_MINUTES + 1).await?;
    server
        .with_session("GET", ME, &old)?
        .assert_unauthenticated("created 2 h 1 min ago, maximum 2 h")?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn sign_out_deletes_the_row_and_clears_the_cookie(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "signout").await?;
    let server = store.settings.serve()?;
    let cookie = server.session(ADMIN, &store.settings.admin_password)?;
    let other = server.session(ADMIN, &store.settings.admin_password)?;
    let mut db = store.sql().await?;
    let hash = id_hash(&mut db, &cookie).await?;

    let response = server.with_session("DELETE", CURRENT_SESSION, &cookie)?;
    assert_eq!(response.status, 204, "sign-out: {}", response.body);
    let cleared = response.session_cookie()?;
    assert!(
        cleared.value.is_empty() && cleared.has("max-age=0"),
        "the cookie is cleared: value {} characters, {:?}",
        cleared.value.len(),
        cleared.attributes
    );

    assert_eq!(
        count(&mut db, BY_COOKIE, &cookie).await?,
        0,
        "the row is gone"
    );
    server
        .with_session("GET", ME, &cookie)?
        .assert_unauthenticated("the old cookie after sign-out")?;
    // The sign-out ends only its own session.
    let me = server.with_session("GET", ME, &other)?;
    assert_eq!(me.status, 200, "the other session: {}", me.body);

    assert!(
        logged_line(&server, &["signed out", r#""username":"admin""#, PEER])?,
        "the sign-out is logged with the username and the address:\n{}",
        server.log()
    );
    assert_log_holds_no_session_id(&server, &cookie, &hash);
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_session_survives_a_control_plane_restart(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "restart").await?;
    let server = store.settings.serve()?;
    let cookie = server.session(ADMIN, &store.settings.admin_password)?;
    drop(server);

    let restarted = store.settings.serve()?;
    let me = restarted.with_session("GET", ME, &cookie)?;
    assert_eq!(me.status, 200, "after the restart: {}", me.body);
    Ok(())
}
