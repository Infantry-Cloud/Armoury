//! Story 1.3 acceptance tests that need no database: the start-up refusal, the 401 envelope,
//! one generic wrong-credential answer, the sign-in limits and the body validation.
//!
//! A wrong or refused sign-in never reaches the database, so these run with the unit tests.

mod blackbox;

use std::time::Duration;

use blackbox::{
    ADMIN, Server, Settings, TestResult,
    auth::{CURRENT_SESSION, ME, SESSIONS},
    becomes_true,
    s3_stub::S3Stub,
    secret,
};
use serde_json::json;

/// The address of every request in these tests: the TCP peer, whatever the headers claim.
const PEER: &str = "127.0.0.1";
/// How long a log line may take to appear after its response.
const LOGGED_WITHIN: Duration = Duration::from_secs(5);
/// An error event in the JSON log.
const ERROR: &str = r#""level":"ERROR""#;

/// A control plane without a database, with `env` on top of the Helm defaults.
fn plane(store: &S3Stub, env: &[(&'static str, &str)]) -> TestResult<(Settings, Server)> {
    let mut settings = Settings::without_database(&store.endpoint())?;
    for (name, value) in env {
        settings.serve_env.push((name, Some((*value).to_owned())));
    }
    let server = settings.serve()?;
    Ok((settings, server))
}

fn logged(server: &Server, text: &str) -> TestResult<bool> {
    becomes_true(LOGGED_WITHIN, || Ok(server.log().contains(text)))
}

#[test]
fn serve_refuses_to_start_without_the_bootstrap_admin_password() -> TestResult {
    let store = S3Stub::start(true)?;
    for (case, value) in [("missing", None), ("empty", Some(String::new()))] {
        let mut settings = Settings::without_database(&store.endpoint())?;
        settings
            .serve_env
            .push(("ARMOURY_BOOTSTRAP_ADMIN_PASSWORD", value));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{case} password:\n{}", run.output);
        assert!(
            run.output.contains("ARMOURY_BOOTSTRAP_ADMIN_PASSWORD"),
            "{case} password: the message names the variable:\n{}",
            run.output
        );
    }
    Ok(())
}

#[test]
fn secured_operations_without_a_session_get_401_and_public_ones_stay_open() -> TestResult {
    let store = S3Stub::start(true)?;
    let (_, server) = plane(&store, &[])?;

    server.get(ME)?.assert_unauthenticated("GET /api/v1/me")?;
    server
        .request("DELETE", CURRENT_SESSION)?
        .assert_unauthenticated("DELETE /api/v1/sessions/current")?;

    // Public operations answer without a cookie; readyz is 503 here only because there is no database.
    assert_eq!(server.get("/api/v1/healthz")?.status, 200, "healthz");
    assert_eq!(server.get("/api/v1/instance")?.status, 200, "instance");
    assert_eq!(server.get("/api/v1/readyz")?.status, 503, "readyz");
    Ok(())
}

#[test]
fn a_session_lookup_without_the_database_fails_closed_with_an_error_log() -> TestResult {
    let store = S3Stub::start(true)?;
    let (_, server) = plane(&store, &[])?;
    assert!(!server.log().contains(ERROR), "no error before the request");

    let cookie = format!("{}{}", secret(), secret());
    server
        .with_session("GET", ME, &cookie)?
        .assert_unauthenticated("a cookie that cannot be looked up")?;
    assert!(
        logged(&server, ERROR)?,
        "the failed lookup is logged as an error:\n{}",
        server.log()
    );
    assert!(
        !server.log().contains(&cookie),
        "the log holds no cookie value"
    );
    Ok(())
}

#[test]
fn wrong_credentials_get_one_generic_401_and_a_log_without_the_credential() -> TestResult {
    let store = S3Stub::start(true)?;
    let (settings, server) = plane(&store, &[])?;
    let wrong_password = secret();
    let unknown = format!("unknown-{}", &secret()[..12]);

    let bad_password = server.sign_in(ADMIN, &wrong_password)?;
    bad_password.assert_refused(401, "invalid_credentials", "wrong password")?;
    // The right password with an unknown username: the answer must not reveal which part was wrong.
    let bad_username = server.sign_in(&unknown, &settings.admin_password)?;
    bad_username.assert_refused(401, "invalid_credentials", "unknown username")?;
    assert_eq!(
        bad_password.body, bad_username.body,
        "both wrong-credential cases get the same answer"
    );

    assert!(
        logged(&server, &unknown)?,
        "the log names the username:\n{}",
        server.log()
    );
    let log = server.log();
    assert!(
        log.contains(PEER),
        "the log names the source address:\n{log}"
    );
    assert!(
        !log.contains(&wrong_password),
        "the log holds no submitted password"
    );
    assert!(
        !log.contains(&settings.admin_password),
        "the log holds no admin password"
    );
    Ok(())
}

#[test]
fn five_failures_block_the_username_even_with_the_right_password() -> TestResult {
    let store = S3Stub::start(true)?;
    let (settings, server) = plane(&store, &[])?;

    for attempt in 1..=5 {
        server.sign_in(ADMIN, &secret())?.assert_refused(
            401,
            "invalid_credentials",
            &format!("failure {attempt}"),
        )?;
    }
    server
        .sign_in(ADMIN, &settings.admin_password)?
        .assert_refused(429, "too_many_attempts", "right password after 5 failures")?;
    server.sign_in(ADMIN, &secret())?.assert_refused(
        429,
        "too_many_attempts",
        "wrong password after 5 failures",
    )?;
    // The block belongs to the username, not to the address.
    server.sign_in("someone-else", &secret())?.assert_refused(
        401,
        "invalid_credentials",
        "another username",
    )?;
    assert!(
        server.log().contains(PEER),
        "the block is logged with the source address"
    );
    Ok(())
}

#[test]
fn the_address_limit_counts_the_peer_address_and_ignores_forwarded_headers() -> TestResult {
    let store = S3Stub::start(true)?;
    let (settings, server) = plane(&store, &[])?;

    // A new username and a new claimed address every time: only the TCP peer address is shared.
    for attempt in 1..=20 {
        let claimed = format!("198.51.100.{attempt}");
        let forwarded = format!("for={claimed}");
        let body = json!({ "username": format!("probe-{attempt}"), "password": secret() });
        server
            .post_json(
                SESSIONS,
                &body.to_string(),
                &[("X-Forwarded-For", &claimed), ("Forwarded", &forwarded)],
            )?
            .assert_refused(401, "invalid_credentials", &format!("attempt {attempt}"))?;
    }
    let body = json!({ "username": ADMIN, "password": settings.admin_password });
    server
        .post_json(
            SESSIONS,
            &body.to_string(),
            &[
                ("X-Forwarded-For", "203.0.113.7"),
                ("Forwarded", "for=203.0.113.7"),
            ],
        )?
        .assert_refused(429, "too_many_attempts", "attempt 21 from the same peer")?;
    Ok(())
}

#[test]
fn the_sign_in_limits_follow_their_settings() -> TestResult {
    let store = S3Stub::start(true)?;

    let (settings, server) = plane(&store, &[("ARMOURY_SIGN_IN_USERNAME_FAILURES", "2")])?;
    for attempt in 1..=2 {
        server.sign_in(ADMIN, &secret())?.assert_refused(
            401,
            "invalid_credentials",
            &format!("failure {attempt} of 2"),
        )?;
    }
    server
        .sign_in(ADMIN, &settings.admin_password)?
        .assert_refused(429, "too_many_attempts", "after 2 failures")?;

    let (_, server) = plane(&store, &[("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", "3")])?;
    for attempt in 1..=3 {
        server
            .sign_in(&format!("probe-{attempt}"), &secret())?
            .assert_refused(
                401,
                "invalid_credentials",
                &format!("attempt {attempt} of 3"),
            )?;
    }
    server.sign_in("probe-4", &secret())?.assert_refused(
        429,
        "too_many_attempts",
        "attempt 4 of 3",
    )?;
    Ok(())
}

#[test]
fn malformed_sign_in_bodies_are_rejected_before_the_credential_check() -> TestResult {
    let store = S3Stub::start(true)?;
    let (_, server) = plane(&store, &[])?;
    // NOTE: the generated `Json` extractor answers 422 for a missing field; maxLength gives 400.
    let cases = [
        ("no password", json!({ "username": ADMIN }), 422),
        ("no username", json!({ "password": secret() }), 422),
        (
            "username of 257",
            json!({ "username": "u".repeat(257), "password": secret() }),
            400,
        ),
        (
            "password of 1025",
            json!({ "username": ADMIN, "password": "p".repeat(1025) }),
            400,
        ),
    ];
    for (case, body, status) in cases {
        let response = server.post_json(SESSIONS, &body.to_string(), &[])?;
        assert_eq!(response.status, status, "{case}: {}", response.body);
    }
    // At the limits the body is valid, so the credential check answers.
    let body = json!({ "username": "u".repeat(256), "password": "p".repeat(1024) });
    server
        .post_json(SESSIONS, &body.to_string(), &[])?
        .assert_refused(401, "invalid_credentials", "username 256, password 1024")?;
    Ok(())
}
