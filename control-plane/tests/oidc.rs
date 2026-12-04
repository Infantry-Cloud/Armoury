//! Story 1.4 OIDC tests that need no database: configuration at start, OIDC off, the authorize
//! redirect, an IdP outage, the address limit, and every callback that must not create a session.
//! A wrongly accepted callback also ends at `oidc_failed` here, because the session store is
//! missing; so each fault must also log its own refusal warning.

mod blackbox;

use std::{
    net::{Ipv4Addr, TcpListener},
    time::{Duration, Instant},
};

use blackbox::{
    ADMIN, Server, Settings, TestResult, becomes_true, closed_port,
    idp::{
        ADMINS, AUTHORIZE, CALLBACK, CLIENT_ID, Discovery, FLOW_COOKIE, Idp, REDIRECT_URL, Started,
        encode_json, encode_query_value, oidc_env,
    },
    s3_stub::S3Stub,
    secret,
};
use serde_json::{Value, json};

const INSTANCE: &str = "/api/v1/instance";
const LOGGED_WITHIN: Duration = Duration::from_secs(5);
/// A warning event in the JSON log.
const WARN: &str = r#""level":"WARN""#;

/// A control plane without a database, with `env` on top of the Helm defaults.
fn plane(store: &S3Stub, env: Vec<(&'static str, Option<String>)>) -> TestResult<Server> {
    let mut settings = Settings::without_database(&store.endpoint())?;
    settings.serve_env.extend(env);
    settings.serve()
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

fn assert_log_holds_none(server: &Server, secrets: &[&str], what: &str) {
    let log = server.log();
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        assert!(
            !log.contains(secret),
            "{what}: the log holds no {secret:?}:\n{log}"
        );
    }
}

/// `oidc_sign_in` of `GET /api/v1/instance`.
fn oidc_sign_in(server: &Server) -> TestResult<Value> {
    let instance = server.get(INSTANCE)?;
    assert_eq!(instance.status, 200, "instance: {}", instance.body);
    Ok(instance.json()?["oidc_sign_in"].clone())
}

/// A callback query with the code and the state of `started`.
fn callback_query(code: &str, started: &Started) -> TestResult<String> {
    Ok(format!(
        "code={}&state={}",
        encode_query_value(code),
        encode_query_value(started.param("state")?)
    ))
}

#[test]
fn serve_refuses_to_start_with_unusable_oidc_settings() -> TestResult {
    let store = S3Stub::start(true)?;
    let client_secret = secret();
    let unmapped_role = json!({ "superuser": ["x"] }).to_string();
    // Each case changes one variable of a valid OIDC configuration.
    for (name, value) in [
        // An `http` issuer is accepted only on a loopback host.
        ("ARMOURY_OIDC_ISSUER", Some("http://idp.example.com")),
        ("ARMOURY_OIDC_ISSUER", Some("not a url")),
        ("ARMOURY_OIDC_CLIENT_ID", None),
        ("ARMOURY_OIDC_REDIRECT_URL", None),
        ("ARMOURY_OIDC_REDIRECT_URL", Some("not a url")),
        ("ARMOURY_OIDC_ROLES", Some("{not json")),
        ("ARMOURY_OIDC_ROLES", Some(unmapped_role.as_str())),
    ] {
        let mut settings = Settings::without_database(&store.endpoint())?;
        settings.serve_env.extend(oidc_env(
            "https://idp.example.com/realms/armoury",
            Some(&client_secret),
        ));
        settings.serve_env.push((name, value.map(str::to_owned)));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{name}={value:?}:\n{}", run.output);
        assert!(
            run.output.contains(name),
            "{name}={value:?}: the message names the variable:\n{}",
            run.output
        );
        assert!(
            !run.output.contains(&client_secret),
            "{name}={value:?}: the message holds no client secret"
        );
    }
    Ok(())
}

#[test]
fn without_an_issuer_oidc_is_off_and_its_routes_are_not_found() -> TestResult {
    let store = S3Stub::start(true)?;
    let server = plane(&store, Vec::new())?;

    assert_eq!(
        oidc_sign_in(&server)?,
        json!(false),
        "instance reports OIDC off"
    );
    for path in [AUTHORIZE.to_owned(), format!("{CALLBACK}?code=c&state=s")] {
        let response = server.get(&path)?;
        assert_eq!(response.status, 404, "{path}: {}", response.body);
        assert_eq!(response.error()?.0, "not_found", "{path}");
        assert!(
            response.cookies_named(FLOW_COOKIE).is_empty(),
            "{path}: no flow cookie"
        );
    }
    Ok(())
}

#[test]
fn a_sign_in_starts_with_pkce_state_and_nonce_and_serve_does_not_contact_the_idp_before()
-> TestResult {
    let store = S3Stub::start(true)?;
    let idp = Idp::start()?;
    let client_secret = secret();
    let server = plane(&store, oidc_env(&idp.issuer(), Some(&client_secret)))?;

    assert_eq!(
        oidc_sign_in(&server)?,
        json!(true),
        "instance reports OIDC on"
    );
    assert_eq!(
        idp.requests(),
        Vec::<String>::new(),
        "serve contacts the IdP only in a sign-in"
    );

    let response = server.get(AUTHORIZE)?;
    assert_eq!(response.status, 303, "authorize: {}", response.body);
    assert!(
        response.cookies_named(blackbox::auth::COOKIE).is_empty(),
        "no session yet"
    );
    let first = server.start_oidc()?;
    let second = server.start_oidc()?;
    assert!(
        first
            .location
            .starts_with(&format!("{}/authorize?", idp.issuer())),
        "the redirect goes to the discovered authorize endpoint: {}",
        first.location
    );
    assert!(
        idp.requests()
            .iter()
            .any(|line| line.starts_with("GET /.well-known/openid-configuration")),
        "discovery is fetched at the sign-in step: {:?}",
        idp.requests()
    );
    for (name, value) in [
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", REDIRECT_URL),
        // The binary default equals the Helm default `global.auth.oidc.scopes`.
        ("scope", "openid profile email"),
        ("code_challenge_method", "S256"),
    ] {
        assert_eq!(first.param(name)?, value, "{name}");
    }
    for name in ["state", "nonce", "code_challenge"] {
        let (one, two) = (first.param(name)?, second.param(name)?);
        assert!(one.len() >= 22, "{name} has at least 128 bits: {one:?}");
        assert_ne!(one, two, "{name} is new for each sign-in");
    }
    assert_eq!(
        first.param("code_challenge")?.len(),
        43,
        "an S256 challenge"
    );

    let cookie = &first.flow_cookie;
    for attribute in [
        "httponly",
        "secure",
        "samesite=lax",
        "path=/",
        "max-age=600",
    ] {
        assert!(
            cookie.has(attribute),
            "the flow cookie has {attribute}: {:?}",
            cookie.attributes
        );
    }
    assert!(
        !cookie
            .attributes
            .iter()
            .any(|attribute| attribute.starts_with("domain")),
        "a __Host- cookie has no Domain"
    );
    assert!(
        !cookie.value.is_empty(),
        "the flow cookie holds the flow state"
    );

    assert_log_holds_none(
        &server,
        &[
            first.param("state")?,
            first.param("nonce")?,
            first.param("code_challenge")?,
            &cookie.value,
            &client_secret,
        ],
        "authorize",
    );
    Ok(())
}

#[test]
fn an_unreachable_idp_sends_the_browser_back_with_idp_unavailable() -> TestResult {
    let store = S3Stub::start(true)?;
    // A port that refuses connections, one that never answers, and a discovery redirect.
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let elsewhere = Idp::start()?;
    let redirecting = Idp::start_with(Discovery::RedirectTo(format!(
        "{}/.well-known/openid-configuration",
        elsewhere.issuer()
    )))?;
    for (case, issuer, within) in [
        (
            "refused",
            format!("http://127.0.0.1:{}", closed_port()?),
            Duration::from_secs(5),
        ),
        // The IdP client has a 10 s timeout.
        (
            "silent",
            format!("http://{}", silent.local_addr()?),
            Duration::from_secs(15),
        ),
        // The IdP client follows no redirect.
        ("redirect", redirecting.issuer(), Duration::from_secs(5)),
    ] {
        let server = plane(&store, oidc_env(&issuer, None))?;
        assert_eq!(
            oidc_sign_in(&server)?,
            json!(true),
            "{case}: OIDC is configured"
        );
        let started = Instant::now();
        let response = server.get(AUTHORIZE)?;
        assert_eq!(response.status, 303, "{case}: {}", response.body);
        assert_eq!(
            response.location()?,
            "/sign-in?error=idp_unavailable",
            "{case}"
        );
        assert!(
            started.elapsed() < within,
            "{case}: answered after {:?}",
            started.elapsed()
        );
        assert!(
            response.cookies_named(blackbox::auth::COOKIE).is_empty(),
            "{case}: no session"
        );
    }
    assert_eq!(
        elsewhere.requests(),
        Vec::<String>::new(),
        "the redirect target is never fetched"
    );

    // An outage after the start: the callback passes its own checks, then discovery fails.
    let server = plane(
        &store,
        oidc_env(&format!("http://127.0.0.1:{}", closed_port()?), None),
    )?;
    let flow = format!("{0}.{0}.{0}", "s".repeat(43));
    let query = format!("code=c&state={}", "s".repeat(43));
    server
        .callback(&query, Some(&flow))?
        .assert_oidc_refused("idp_unavailable", "callback during an outage")?;
    Ok(())
}

#[test]
fn authorize_counts_against_the_sign_in_address_limit() -> TestResult {
    let store = S3Stub::start(true)?;
    let mut env = oidc_env(&format!("http://127.0.0.1:{}", closed_port()?), None);
    env.push(("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", Some("3".to_owned())));
    let server = plane(&store, env)?;

    // axum serves HEAD with the GET handler, so a HEAD start also reaches the IdP and counts.
    for method in ["GET", "HEAD"] {
        let response = server.request(method, AUTHORIZE)?;
        assert_eq!(
            response.status, 303,
            "{method} authorize: {}",
            response.body
        );
    }
    server.sign_in(ADMIN, &secret())?.assert_refused(
        401,
        "invalid_credentials",
        "the third attempt",
    )?;
    let blocked = server.get(AUTHORIZE)?;
    assert_eq!(blocked.status, 429, "the fourth attempt: {}", blocked.body);
    assert_eq!(blocked.error()?.0, "too_many_attempts");
    server.sign_in(ADMIN, &secret())?.assert_refused(
        429,
        "too_many_attempts",
        "a password sign-in after it",
    )?;
    Ok(())
}

#[test]
fn a_user_whose_claims_map_to_no_role_is_denied_without_a_session() -> TestResult {
    let store = S3Stub::start(true)?;
    let idp = Idp::start()?;
    let server = plane(&store, oidc_env(&idp.issuer(), None))?;

    for (case, groups) in [
        ("unmapped groups", Some(json!(["contractors", "visitors"]))),
        ("unmapped string", Some(json!("contractors"))),
        ("no role claim", None),
    ] {
        let started = server.start_oidc()?;
        let username = format!("denied-{}", secret());
        let mut claims = idp.claims(&format!("sub-{case}"), started.param("nonce")?);
        claims["preferred_username"] = json!(username);
        if let Some(groups) = groups {
            claims["groups"] = groups;
        }
        let code = idp.grant(idp.sign(&claims)?, started.param("code_challenge")?);
        let response = server.callback(
            &callback_query(&code, &started)?,
            Some(&started.flow_cookie.value),
        )?;
        response.assert_oidc_refused("no_role", case)?;

        assert!(
            logged_line(&server, &[WARN, &username])?,
            "{case}: a warning names the user:\n{}",
            server.log()
        );
    }
    assert!(
        logged_line(&server, &[WARN, "contractors"])?,
        "the warning holds the claim values:\n{}",
        server.log()
    );
    Ok(())
}

/// One way a callback can be wrong; each must end at `oidc_failed` without a session.
#[derive(Clone, Copy, Debug)]
enum Fault {
    StateMismatch,
    NoFlowCookie,
    IdpError,
    NoCode,
    UnknownCode,
    NonceMismatch,
    TamperedPayload,
    Unsigned,
    WrongAudience,
    WrongIssuer,
    Expired,
}

#[test]
fn a_tampered_or_failed_callback_is_refused_without_a_session() -> TestResult {
    let store = S3Stub::start(true)?;
    let idp = Idp::start()?;
    let client_secret = secret();
    let mut env = oidc_env(&idp.issuer(), Some(&client_secret));
    env.push(("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", Some("100".to_owned())));
    let server = plane(&store, env)?;

    for fault in [
        Fault::StateMismatch,
        Fault::NoFlowCookie,
        Fault::IdpError,
        Fault::NoCode,
        Fault::UnknownCode,
        Fault::NonceMismatch,
        Fault::TamperedPayload,
        Fault::Unsigned,
        Fault::WrongAudience,
        Fault::WrongIssuer,
        Fault::Expired,
    ] {
        let started = server.start_oidc()?;
        let state = started.param("state")?;
        // An admin in every case: only the fault may stop the sign-in.
        let mut claims = idp.claims("sub-admin", started.param("nonce")?);
        claims["preferred_username"] = json!("mallory");
        claims["groups"] = json!([ADMINS]);
        match fault {
            Fault::NonceMismatch => claims["nonce"] = json!(format!("other-{}", secret())),
            Fault::WrongAudience => claims["aud"] = json!("another-client"),
            Fault::WrongIssuer => claims["iss"] = json!("https://evil.example.com"),
            Fault::Expired => {
                let past = claims["iat"].as_u64().unwrap_or_default() - 3600;
                claims["iat"] = json!(past);
                claims["exp"] = json!(past + 300);
            }
            _ => {}
        }
        let id_token = match fault {
            Fault::TamperedPayload => {
                let signed = idp.sign(&claims)?;
                let parts: Vec<&str> = signed.split('.').collect();
                claims["sub"] = json!("sub-someone-else");
                format!("{}.{}.{}", parts[0], encode_json(&claims), parts[2])
            }
            Fault::Unsigned => format!(
                "{}.{}.",
                encode_json(&json!({ "alg": "none", "typ": "JWT" })),
                encode_json(&claims)
            ),
            _ => idp.sign(&claims)?,
        };
        let code = idp.grant(id_token.clone(), started.param("code_challenge")?);
        let cookie = Some(started.flow_cookie.value.as_str());
        let (query, cookie) = match fault {
            Fault::StateMismatch => (
                format!("code={code}&state=x{}", encode_query_value(state)),
                cookie,
            ),
            Fault::NoFlowCookie => (callback_query(&code, &started)?, None),
            Fault::IdpError => (
                format!("error=access_denied&state={}", encode_query_value(state)),
                cookie,
            ),
            Fault::NoCode => (format!("state={}", encode_query_value(state)), cookie),
            Fault::UnknownCode => (
                callback_query(&format!("unknown-{}", secret()), &started)?,
                cookie,
            ),
            _ => (callback_query(&code, &started)?, cookie),
        };
        let refusals_before = refusals(&server);
        let response = server.callback(&query, cookie)?;
        let what = format!("{fault:?}");
        response.assert_oidc_refused("oidc_failed", &what)?;
        assert!(
            becomes_true(LOGGED_WITHIN, || Ok(
                refusals(&server) == refusals_before + 1
            ))?,
            "{what}: the callback is refused by a check, not by the missing session store:\n{}",
            server.log()
        );
        assert_log_holds_none(
            &server,
            &[
                &code,
                state,
                started.param("nonce")?,
                &started.flow_cookie.value,
                &id_token,
                &client_secret,
            ],
            &what,
        );
    }
    Ok(())
}

/// The warnings of refused OIDC callbacks so far.
fn refusals(server: &Server) -> usize {
    server
        .log()
        .lines()
        .filter(|line| line.contains(WARN) && line.contains(r#""outcome":"oidc_failed""#))
        .count()
}
