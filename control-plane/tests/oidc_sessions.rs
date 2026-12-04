//! Story 1.4 OIDC database tests (`test-db` step): a mapped user gets a session with its role,
//! and the bootstrap admin still signs in while the IdP is unreachable.

mod blackbox;

use std::time::Duration;

use blackbox::{
    ADMIN, TestResult,
    auth::ME,
    becomes_true, closed_port,
    database::Store,
    idp::{
        ADMINS, ANALYSTS, AUDITORS, AUTHORIZE, FLOW_COOKIE, Idp, REDIRECT_URL, encode_query_value,
        oidc_env,
    },
    secret,
};
use serde_json::{Value, json};
use sqlx::{PgPool, query_as, query_scalar};

/// One OIDC user: the extra ID-token claims and the session it must get.
struct Case {
    sub: &'static str,
    claims: Value,
    username: &'static str,
    role: &'static str,
}

#[sqlx::test(migrations = false)]
async fn a_mapped_user_signs_in_with_the_highest_mapped_role(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "oidc").await?;
    let idp = Idp::start()?;
    let client_secret = secret();
    store.settings.serve_env = oidc_env(&idp.issuer(), Some(&client_secret));
    let server = store.settings.serve()?;

    for case in [
        // Two mapped groups: the higher role wins.
        Case {
            sub: "sub-ana",
            claims: json!({ "preferred_username": "ana", "email": "ana@example.com", "groups": [AUDITORS, ANALYSTS, "other"] }),
            username: "ana",
            role: "analyst",
        },
        // A string claim; no preferred_username, so the username is the email.
        Case {
            sub: "sub-erin",
            claims: json!({ "email": "erin@example.com", "groups": ADMINS }),
            username: "erin@example.com",
            role: "admin",
        },
        // Neither preferred_username nor email: the username is the subject.
        Case {
            sub: "sub-ola",
            claims: json!({ "groups": [AUDITORS] }),
            username: "sub-ola",
            role: "auditor",
        },
    ] {
        let started = server.start_oidc()?;
        let (state, nonce) = (started.param("state")?, started.param("nonce")?);
        let mut claims = idp.claims(case.sub, nonce);
        for (name, value) in case.claims.as_object().into_iter().flatten() {
            claims[name] = value.clone();
        }
        let id_token = idp.sign(&claims)?;
        let code = idp.grant(id_token.clone(), started.param("code_challenge")?);
        let query = format!(
            "code={}&state={}",
            encode_query_value(&code),
            encode_query_value(state)
        );
        let response = server.callback(&query, Some(&started.flow_cookie.value))?;

        assert_eq!(
            response.status, 303,
            "{}: callback: {}",
            case.username, response.body
        );
        assert_eq!(response.location()?, "/", "{}", case.username);
        let session = response.session_cookie()?;
        for attribute in [
            "httponly",
            "secure",
            "samesite=strict",
            "path=/",
            "max-age=86400",
        ] {
            assert!(
                session.has(attribute),
                "{}: Set-Cookie has {attribute}: {:?}",
                case.username,
                session.attributes
            );
        }
        let flow = response.cookie(FLOW_COOKIE)?;
        assert!(
            flow.value.is_empty() && flow.has("max-age=0"),
            "{}: the flow cookie is cleared",
            case.username
        );

        let me = server.with_session("GET", ME, &session.value)?;
        assert_eq!(
            me.status, 200,
            "{}: GET /api/v1/me: {}",
            case.username, me.body
        );
        let user = me.json()?;
        assert_eq!(
            (user["username"].as_str(), user["role"].as_str()),
            (Some(case.username), Some(case.role))
        );

        let row: (String, String, String) = query_as(
            "SELECT user_id, username, role::text FROM public.sessions \
             WHERE id_hash = sha256(decode($1, 'hex'))",
        )
        .bind(&session.value)
        .fetch_one(&mut store.sql().await?)
        .await?;
        let user_id = format!("{}#{}", idp.issuer(), case.sub);
        assert_eq!(
            row,
            (user_id, case.username.to_owned(), case.role.to_owned()),
            "the session row"
        );

        // The confidential client sent its secret and the PKCE verifier of this sign-in.
        let exchange = idp
            .token_requests()
            .pop()
            .ok_or("the IdP got no token request")?;
        assert!(
            exchange.granted,
            "{}: the IdP granted the code: {:?}",
            case.username, exchange.form
        );
        assert_eq!(
            exchange.client_secret.as_deref(),
            Some(client_secret.as_str()),
            "the client secret"
        );
        assert_eq!(
            exchange.form.get("redirect_uri").map(String::as_str),
            Some(REDIRECT_URL)
        );
        let verifier = exchange
            .form
            .get("code_verifier")
            .cloned()
            .unwrap_or_default();

        let log = server.log();
        for (what, value) in [
            ("code", code.as_str()),
            ("state", state),
            ("nonce", nonce),
            ("verifier", verifier.as_str()),
            ("ID token", id_token.as_str()),
            ("flow cookie", started.flow_cookie.value.as_str()),
            ("session cookie", session.value.as_str()),
            ("client secret", client_secret.as_str()),
        ] {
            assert!(
                !value.is_empty() && !log.contains(value),
                "{}: the log holds no {what}",
                case.username
            );
        }
    }

    let username = r#""username":"ana""#;
    assert!(
        becomes_true(Duration::from_secs(5), || Ok(server
            .log()
            .lines()
            .any(|line| line.contains("signed in") && line.contains(username))))?,
        "the OIDC sign-in is logged with the username:\n{}",
        server.log()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_public_client_with_custom_claims_signs_in_with_pkce_only(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "oidcpublic").await?;
    let idp = Idp::start()?;
    store.settings.serve_env = oidc_env(&idp.issuer(), None);
    store.settings.serve_env.extend([
        ("ARMOURY_OIDC_SCOPES", Some("openid groups".to_owned())),
        ("ARMOURY_OIDC_USERNAME_CLAIM", Some("email".to_owned())),
        ("ARMOURY_OIDC_ROLE_CLAIM", Some("roles".to_owned())),
    ]);
    let server = store.settings.serve()?;

    let started = server.start_oidc()?;
    assert_eq!(started.param("scope")?, "openid groups");
    let mut claims = idp.claims("sub-pat", started.param("nonce")?);
    // The default claim names hold other values, so a default in use shows.
    claims["preferred_username"] = json!("pat");
    claims["groups"] = json!([ADMINS]);
    claims["email"] = json!("pat@example.com");
    claims["roles"] = json!([AUDITORS]);
    let code = idp.grant(idp.sign(&claims)?, started.param("code_challenge")?);
    let query = format!(
        "code={}&state={}",
        encode_query_value(&code),
        encode_query_value(started.param("state")?)
    );
    let response = server.callback(&query, Some(&started.flow_cookie.value))?;

    assert_eq!(response.status, 303, "callback: {}", response.body);
    assert_eq!(response.location()?, "/");
    let session = response.session_cookie()?;
    let me = server.with_session("GET", ME, &session.value)?.json()?;
    assert_eq!(
        (me["username"].as_str(), me["role"].as_str()),
        (Some("pat@example.com"), Some("auditor"))
    );
    let exchange = idp
        .token_requests()
        .pop()
        .ok_or("the IdP got no token request")?;
    assert!(
        exchange.granted,
        "the IdP granted the code: {:?}",
        exchange.form
    );
    assert_eq!(
        exchange.client_secret, None,
        "a public client sends no secret"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_bootstrap_admin_signs_in_while_the_idp_is_unreachable(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "outage").await?;
    store.settings.serve_env = oidc_env(
        &format!("http://127.0.0.1:{}", closed_port()?),
        Some(&secret()),
    );
    let server = store.settings.serve()?;

    let response = server.sign_in(ADMIN, &store.settings.admin_password)?;
    assert_eq!(
        response.status, 201,
        "bootstrap sign-in during the outage: {}",
        response.body
    );
    assert_eq!(response.json()?["role"], "admin");
    let me = server.with_session("GET", ME, &response.session_cookie()?.value)?;
    assert_eq!(me.status, 200, "GET /api/v1/me: {}", me.body);

    let authorize = server.get(AUTHORIZE)?;
    assert_eq!(authorize.status, 303, "authorize: {}", authorize.body);
    assert_eq!(authorize.location()?, "/sign-in?error=idp_unavailable");
    let rows: i64 = query_scalar("SELECT count(*) FROM public.sessions")
        .fetch_one(&mut store.sql().await?)
        .await?;
    assert_eq!(rows, 1, "only the bootstrap session exists");
    Ok(())
}
