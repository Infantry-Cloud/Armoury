//! Story 1.4 OIDC callback tests without a database: every callback that must not create a session.
//! A wrongly accepted callback also ends at `oidc_failed` (no session store), so each fault must log its own refusal.

mod blackbox;

use blackbox::{
    Server, Settings, TestResult, assert_log_holds_none, becomes_true, closed_port,
    form::encode_query_value,
    idp::{ADMINS, Discovery, Idp, encode_json, oidc_env},
    logged_line,
    s3_stub::S3Stub,
    secret,
};
use serde_json::json;

const LOGGED_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);
/// A warning and an error event in the JSON log.
const WARN: &str = r#""level":"WARN""#;
const ERROR: &str = r#""level":"ERROR""#;

/// A control plane without a database, with `env` on top of the Helm defaults.
fn plane(store: &S3Stub, env: Vec<(&'static str, Option<String>)>) -> TestResult<Server> {
    Settings::serve_without_database(&store.endpoint(), env)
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
            &started.callback_query(&code)?,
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

    // An empty username claim counts as absent: the username is the email.
    let started = server.start_oidc()?;
    let email = format!("{}@example.com", secret());
    let mut claims = idp.claims("sub-empty-name", started.param("nonce")?);
    claims["preferred_username"] = json!("");
    claims["email"] = json!(email);
    let code = idp.grant(idp.sign(&claims)?, started.param("code_challenge")?);
    server
        .callback(
            &started.callback_query(&code)?,
            Some(&started.flow_cookie.value),
        )?
        .assert_oidc_refused("no_role", "empty username claim")?;
    let username = format!(r#""username":"{email}""#);
    assert!(
        logged_line(&server, &[WARN, &username])?,
        "the username falls back to the email:\n{}",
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
    /// HS256 keyed with the client secret (algorithm confusion): only RS256 from the JWKS counts.
    HmacWithClientSecret,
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
        Fault::HmacWithClientSecret,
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
            Fault::HmacWithClientSecret => Idp::sign_hs256(&claims, &client_secret),
            _ => idp.sign(&claims)?,
        };
        let code = idp.grant(id_token.clone(), started.param("code_challenge")?);
        let cookie = Some(started.flow_cookie.value.as_str());
        let (query, cookie) = match fault {
            Fault::StateMismatch => (
                format!("code={code}&state=x{}", encode_query_value(state)),
                cookie,
            ),
            Fault::NoFlowCookie => (started.callback_query(&code)?, None),
            Fault::IdpError => (
                format!("error=access_denied&state={}", encode_query_value(state)),
                cookie,
            ),
            Fault::NoCode => (format!("state={}", encode_query_value(state)), cookie),
            Fault::UnknownCode => (
                started.callback_query(&format!("unknown-{}", secret()))?,
                cookie,
            ),
            _ => (started.callback_query(&code)?, cookie),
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

/// A valid admin callback against `server`: only an outage or a store failure can stop it.
fn admin_callback(server: &Server, idp: &Idp) -> TestResult<blackbox::Response> {
    let started = server.start_oidc()?;
    let mut claims = idp.claims("sub-admin", started.param("nonce")?);
    claims["preferred_username"] = json!("ada");
    claims["groups"] = json!([ADMINS]);
    let code = idp.grant(idp.sign(&claims)?, started.param("code_challenge")?);
    server.callback(
        &started.callback_query(&code)?,
        Some(&started.flow_cookie.value),
    )
}

#[test]
fn a_token_endpoint_outage_sends_the_browser_back_with_idp_unavailable() -> TestResult {
    let store = S3Stub::start(true)?;
    // Discovery and JWKS answer; the token endpoint refuses connections.
    let token_endpoint = format!("http://127.0.0.1:{}/token", closed_port()?);
    let idp = Idp::start_with(Discovery::TokenEndpoint(token_endpoint))?;
    let server = plane(&store, oidc_env(&idp.issuer(), None))?;

    admin_callback(&server, &idp)?
        .assert_oidc_refused("idp_unavailable", "token endpoint outage")?;
    let outcome = r#""outcome":"idp_unavailable""#;
    assert!(
        logged_line(&server, &[WARN, outcome, "Connection refused"])?,
        "the warning names the cause:\n{}",
        server.log()
    );
    assert_eq!(refusals(&server), 0, "an outage is not an `oidc_failed`");
    Ok(())
}

#[test]
fn a_session_store_failure_after_a_valid_callback_is_refused_with_an_error_log() -> TestResult {
    let store = S3Stub::start(true)?;
    let idp = Idp::start()?;
    let server = plane(&store, oidc_env(&idp.issuer(), None))?;

    // This control plane has no database, so the session of a valid sign-in cannot be stored.
    admin_callback(&server, &idp)?.assert_oidc_refused("oidc_failed", "no session store")?;
    assert!(
        logged_line(&server, &[ERROR, "OIDC sign-in failed"])?,
        "the store failure is logged as an error:\n{}",
        server.log()
    );
    assert_eq!(refusals(&server), 0, "no check refused the callback");
    Ok(())
}
