//! Story 1.3 tests that need no database (a refused sign-in never reaches it): start-up checks,
//! error envelopes, the generic wrong-credential answer, the sign-in limits and body validation.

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

/// The address of every request in these tests (the TCP peer, whatever the headers claim), as the
/// log field of a sign-in; the start-up line also holds `127.0.0.1`, so the field name matters.
const PEER: &str = r#""address":"127.0.0.1""#;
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

/// True when one log line holds every part.
fn logged_line(server: &Server, parts: &[&str]) -> TestResult<bool> {
    becomes_true(LOGGED_WITHIN, || {
        Ok(server
            .log()
            .lines()
            .any(|line| parts.iter().all(|part| line.contains(part))))
    })
}

/// Longer than the 2 s windows of the settings test, shorter than its 4 s block.
const PAST_THE_WINDOW: Duration = Duration::from_millis(2500);
/// After `PAST_THE_WINDOW`, the rest of the 4 s block.
const TO_THE_BLOCK_END: Duration = Duration::from_millis(2000);
/// The start-up message of a credential that the sign-in validation refuses.
const UNUSABLE: &str = "cannot sign in";

#[test]
fn serve_refuses_to_start_with_unusable_settings() -> TestResult {
    let store = S3Stub::start(true)?;
    // A bad duration or count names its variable; a bad credential names only the fault.
    for (name, value, message) in [
        ("ARMOURY_SESSION_IDLE_TIMEOUT", "0s", None),
        ("ARMOURY_SESSION_MAX_LIFETIME", "soon", None),
        ("ARMOURY_SIGN_IN_USERNAME_WINDOW", "15x", None),
        ("ARMOURY_SIGN_IN_USERNAME_BLOCK", "1d", None),
        ("ARMOURY_SIGN_IN_ADDRESS_WINDOW", "-5m", None),
        ("ARMOURY_SIGN_IN_USERNAME_FAILURES", "0", None),
        ("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", "many", None),
        (
            "ARMOURY_BOOTSTRAP_ADMIN_PASSWORD",
            "has<b>tag",
            Some(UNUSABLE),
        ),
        (
            "ARMOURY_BOOTSTRAP_ADMIN_PASSWORD",
            "ends-in-a-newline\n",
            Some(UNUSABLE),
        ),
    ] {
        let mut settings = Settings::without_database(&store.endpoint())?;
        settings.serve_env.push((name, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{name}={value:?}:\n{}", run.output);
        let expected = message.unwrap_or(name);
        assert!(
            run.output.contains(expected),
            "{name}={value:?}: the message holds {expected:?}:\n{}",
            run.output
        );
        assert!(
            !run.output.contains("has<b>tag"),
            "the message holds no password"
        );
    }
    Ok(())
}

#[test]
fn a_failing_session_store_gets_the_500_envelope_and_no_cookie() -> TestResult {
    let store = S3Stub::start(true)?;
    let (settings, server) = plane(&store, &[])?;
    // The right credential reaches the session store, which has no database here.
    server
        .sign_in(ADMIN, &settings.admin_password)?
        .assert_refused(500, "internal", "no database")?;
    assert!(
        logged(&server, ERROR)?,
        "the failure is logged:\n{}",
        server.log()
    );
    assert!(
        !server.log().contains(&settings.admin_password),
        "the log holds no password"
    );
    Ok(())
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

    // A sign-out that cannot check its session still removes the cookie from the browser.
    let sign_out = server.with_session("DELETE", CURRENT_SESSION, &cookie)?;
    sign_out.assert_unauthenticated("a sign-out that cannot be looked up")?;
    let cleared = sign_out.session_cookie()?;
    assert!(
        cleared.value.is_empty() && cleared.has("max-age=0"),
        "the cookie is cleared: {:?}",
        cleared.attributes
    );
    let me = server.with_session("GET", ME, &cookie)?;
    assert!(
        me.header_values("set-cookie").is_empty(),
        "only a sign-out clears the cookie on 401"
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
        logged_line(&server, &["username is blocked", PEER])?,
        "the block is logged with the source address:\n{}",
        server.log()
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
    assert!(
        logged_line(&server, &["address limit is reached", "127.0.0.1"])?,
        "the refusal is logged with the source address:\n{}",
        server.log()
    );
    Ok(())
}

#[test]
fn the_sign_in_limits_follow_their_settings() -> TestResult {
    let store = S3Stub::start(true)?;
    let username_limits = [
        ("ARMOURY_BOOTSTRAP_ADMIN_USERNAME", "operator"),
        ("ARMOURY_SIGN_IN_USERNAME_FAILURES", "2"),
        // Different values: swapped settings would block at "failure 1 again".
        ("ARMOURY_SIGN_IN_USERNAME_WINDOW", "2s"),
        ("ARMOURY_SIGN_IN_USERNAME_BLOCK", "4s"),
    ];
    let (settings, server) = plane(&store, &username_limits)?;
    let refuse = |status, code, what: &str| -> TestResult {
        server
            .sign_in("operator", &secret())?
            .assert_refused(status, code, what)
    };
    // The configured username is the admin: its right password reaches the (missing) store.
    server
        .sign_in(ADMIN, &settings.admin_password)?
        .assert_refused(401, "invalid_credentials", "the default username")?;
    server
        .sign_in("operator", &settings.admin_password)?
        .assert_refused(500, "internal", "the configured username")?;
    refuse(401, "invalid_credentials", "failure 1")?;
    std::thread::sleep(PAST_THE_WINDOW);
    refuse(
        401,
        "invalid_credentials",
        "failure 1 again: the window dropped the first",
    )?;
    refuse(401, "invalid_credentials", "failure 2 of 2")?;
    refuse(429, "too_many_attempts", "blocked after 2 failures")?;
    std::thread::sleep(PAST_THE_WINDOW);
    refuse(
        429,
        "too_many_attempts",
        "still blocked: the block lasts 4 s, not the 2 s window",
    )?;
    std::thread::sleep(TO_THE_BLOCK_END);
    refuse(401, "invalid_credentials", "the 4 s block has ended")?;

    let address_limits = [
        ("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", "3"),
        ("ARMOURY_SIGN_IN_ADDRESS_WINDOW", "2s"),
    ];
    let (_, server) = plane(&store, &address_limits)?;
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
    std::thread::sleep(PAST_THE_WINDOW);
    server.sign_in("probe-5", &secret())?.assert_refused(
        401,
        "invalid_credentials",
        "the 2 s address window has passed",
    )?;
    Ok(())
}

#[test]
fn malformed_sign_in_bodies_are_rejected_before_the_credential_check() -> TestResult {
    let store = S3Stub::start(true)?;
    let (_, server) = plane(&store, &[])?;
    let long_password = "p".repeat(1025);
    let cases = [
        ("no password", json!({ "username": ADMIN })),
        ("no username", json!({ "password": secret() })),
        (
            "username of 257",
            json!({ "username": "u".repeat(257), "password": secret() }),
        ),
        (
            "password of 1025",
            json!({ "username": ADMIN, "password": long_password }),
        ),
        (
            "password with an HTML tag",
            json!({ "username": ADMIN, "password": "pass<b>word" }),
        ),
    ];
    for (case, body) in cases {
        let response = server.post_json(SESSIONS, &body.to_string(), &[])?;
        response.assert_refused(400, "invalid_request", case)?;
        assert!(
            !response.body.contains(&long_password) && !response.body.contains("pass<b>word"),
            "{case}: the answer does not echo the password: {}",
            response.body
        );
    }
    // At the limits the body is valid, so the credential check answers.
    let body = json!({ "username": "u".repeat(256), "password": "p".repeat(1024) });
    server
        .post_json(SESSIONS, &body.to_string(), &[])?
        .assert_refused(401, "invalid_credentials", "username 256, password 1024")?;
    Ok(())
}
