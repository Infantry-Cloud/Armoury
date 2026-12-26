//! Story 1.4 role-based access tests (`test-db` step): the route test (every route with every
//! caller) and the read-only auth configuration. Role sessions are rows that the test stores.

use std::collections::BTreeSet;

use crate::blackbox::{
    ADMIN, Response, Server, TestResult,
    database::Store,
    idp::{ADMINS, ANALYSTS, AUDITORS, AUTH_CONFIG, CLIENT_ID, REDIRECT_URL, oidc_env},
    secret,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;

/// The policy table that `gen:api` derives from `api/openapi.yaml` and the middleware reads.
const OPERATIONS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/auth/generated/operations.json"
);
const ROLES: [&str; 3] = ["auditor", "analyst", "admin"];

#[derive(Debug, Deserialize)]
struct Operation {
    method: String,
    path: String,
    operation_id: String,
    role: String,
    public: bool,
    role_setting: Option<String>,
    ci_token: bool,
}

#[derive(Clone, Copy, Debug)]
enum Caller {
    Anonymous,
    Role(&'static str),
    /// `Authorization: Bearer`, sent with a valid admin cookie: it is never a user.
    CiToken,
}

fn rank(role: &str) -> TestResult<usize> {
    ROLES
        .iter()
        .position(|candidate| *candidate == role)
        .ok_or_else(|| format!("unknown role {role:?}").into())
}

fn operations() -> TestResult<Vec<Operation>> {
    let text =
        std::fs::read_to_string(OPERATIONS).map_err(|error| format!("{OPERATIONS}: {error}"))?;
    Ok(serde_json::from_str(&text)?)
}

/// The path with each `{parameter}` filled in.
fn concrete(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if segment.starts_with('{') {
                "00000000-0000-0000-0000-000000000000"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

async fn call(
    store: &Store,
    server: &Server,
    operation: &Operation,
    caller: Caller,
) -> TestResult<Response> {
    let mut headers = Vec::new();
    let cookie = match caller {
        Caller::Anonymous => None,
        Caller::Role(role) => Some(store.session_for(role).await?),
        Caller::CiToken => Some(store.session_for("admin").await?),
    };
    let cookie = cookie.map(|value| format!("{}={value}", crate::blackbox::auth::COOKIE));
    let bearer = format!("Bearer {}", secret());
    if let Some(cookie) = &cookie {
        headers.push(("Cookie", cookie.as_str()));
    }
    if matches!(caller, Caller::CiToken) {
        headers.push(("Authorization", bearer.as_str()));
    }
    let body = match operation.method.as_str() {
        "POST" | "PUT" | "PATCH" => {
            headers.push(("Content-Type", "application/json"));
            "{}"
        }
        _ => "",
    };
    server.send(
        &operation.method,
        &concrete(&operation.path),
        &headers,
        body,
    )
}

#[sqlx::test(migrations = false)]
async fn every_route_admits_its_role_and_above_and_refuses_every_other_caller(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "routes").await?;
    // Every route is called several times; the sign-in routes count against the address limit.
    store.settings.serve_env = vec![("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", Some("1000".to_owned()))];
    let server = store.settings.serve()?;

    let operations = operations()?;
    let ids: BTreeSet<&str> = operations
        .iter()
        .map(|operation| operation.operation_id.as_str())
        .collect();
    for id in [
        "createSession",
        "deleteCurrentSession",
        "getMe",
        "getInstance",
        "getAuthConfig",
        "startOidcSignIn",
        "finishOidcSignIn",
        "getMyPreferences",
        "updateMyPreferences",
        "getEvidenceVerification",
        "listAuditEntries",
        "getAuditEntry",
        "getHealth",
        "listConnections",
        "createConnection",
        "testConnection",
        "updateConnection",
        "deleteConnection",
        "listClusters",
        "createCluster",
        "createClusterEnrollment",
        "revokeCluster",
        "listClusterContainers",
        "recordDecision",
        "listFindingPlaces",
        "exportVex",
        "importVexDocument",
        "listVexDocuments",
        "listVexStatements",
    ] {
        assert!(ids.contains(id), "the policy table has {id}: {ids:?}");
    }
    // Story 3.1: every role reads the clusters; only an admin creates, re-issues or revokes.
    // Story 3.2: every role reads a cluster's running containers.
    for (id, role) in [
        ("listClusters", "auditor"),
        ("listClusterContainers", "auditor"),
        ("createCluster", "admin"),
        ("createClusterEnrollment", "admin"),
        ("revokeCluster", "admin"),
        // Story 5.3: an auditor reads the decisions and records none.
        ("recordDecision", "analyst"),
        // Story 5.8: every role reads the status of each place.
        ("listFindingPlaces", "auditor"),
        // Story 5.5: every role reads the whole audit trail.
        ("listAuditEntries", "auditor"),
        ("getAuditEntry", "auditor"),
        // Story 5.6: every role exports the decisions.
        ("exportVex", "auditor"),
        // Story 5.7: an analyst imports a vendor's document; every role reads what vendors say.
        ("importVexDocument", "analyst"),
        ("listVexDocuments", "auditor"),
        ("listVexStatements", "auditor"),
    ] {
        let declared: Vec<&str> = operations
            .iter()
            .filter(|operation| operation.operation_id == id)
            .map(|operation| operation.role.as_str())
            .collect();
        assert_eq!(declared, [role], "the role of {id}");
    }

    let callers = [
        Caller::Anonymous,
        Caller::Role("auditor"),
        Caller::Role("analyst"),
        Caller::Role("admin"),
        Caller::CiToken,
    ];
    let mut wrong = Vec::new();
    for operation in &operations {
        for caller in callers {
            let response = call(&store, &server, operation, caller).await?;
            let status = response.status;
            // (forbidden, unauthenticated) as the policy requires them.
            let expected = match caller {
                Caller::Anonymous => (false, !operation.public),
                Caller::Role(role) => (rank(role)? < rank(&operation.role)?, false),
                // Until Story 11.1 a marked route cannot verify the token, so it answers 401.
                Caller::CiToken => (!operation.ci_token, operation.ci_token),
            };
            let code = response.error().map(|(code, _)| code).unwrap_or_default();
            let envelope = match status {
                403 => code == "forbidden",
                401 => code == "unauthenticated",
                _ => true,
            };
            if (status == 403, status == 401) != expected || !envelope {
                wrong.push(format!(
                    "{} {} ({}, role {}, setting {:?}) as {caller:?}: {status} {}",
                    operation.method,
                    operation.path,
                    operation.operation_id,
                    operation.role,
                    operation.role_setting,
                    response.body
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} calls break the policy:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn every_role_reads_the_auth_config_with_secrets_redacted(superuser: PgPool) -> TestResult {
    let mut store = Store::create(&superuser, "authconfig").await?;
    let issuer = "https://idp.example.com/realms/armoury";
    let client_secret = secret();
    // The issuer is never contacted: the configuration is read, not discovered.
    store.settings.serve_env = oidc_env(issuer, Some(&client_secret));
    // Distinct values, so that a swapped field shows.
    store.settings.serve_env.extend([
        ("ARMOURY_SESSION_IDLE_TIMEOUT", Some("2h".to_owned())),
        ("ARMOURY_SESSION_MAX_LIFETIME", Some("10h".to_owned())),
        ("ARMOURY_SIGN_IN_USERNAME_FAILURES", Some("6".to_owned())),
        ("ARMOURY_SIGN_IN_USERNAME_WINDOW", Some("7m".to_owned())),
        ("ARMOURY_SIGN_IN_USERNAME_BLOCK", Some("9m".to_owned())),
        ("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", Some("31".to_owned())),
        ("ARMOURY_SIGN_IN_ADDRESS_WINDOW", Some("11m".to_owned())),
        ("ARMOURY_OIDC_SCOPES", Some("openid groups".to_owned())),
        ("ARMOURY_OIDC_USERNAME_CLAIM", Some("email".to_owned())),
        ("ARMOURY_OIDC_ROLE_CLAIM", Some("roles".to_owned())),
    ]);
    let server = store.settings.serve()?;
    let password = store.settings.admin_password.clone();

    let auditor = store.session_for("auditor").await?;
    let response = server.with_session("GET", AUTH_CONFIG, &auditor)?;
    assert_eq!(response.status, 200, "auditor: {}", response.body);

    let admin = server.session(ADMIN, &password)?;
    let expected = json!({
        "bootstrap_admin": { "username": ADMIN },
        "session": { "idle_timeout_seconds": 7200, "max_lifetime_seconds": 36000 },
        "sign_in_limits": {
            "username_failures": 6, "username_window_seconds": 420,
            "username_block_seconds": 540, "address_attempts": 31, "address_window_seconds": 660
        },
        "oidc": {
            "issuer": issuer, "client_id": CLIENT_ID, "client_secret": "redacted",
            "redirect_url": REDIRECT_URL, "scopes": ["openid", "groups"],
            "username_claim": "email", "role_claim": "roles",
            "roles": { "admin": [ADMINS], "analyst": [ANALYSTS], "auditor": [AUDITORS] }
        }
    });
    for (role, cookie) in [
        ("auditor", auditor),
        ("analyst", store.session_for("analyst").await?),
        ("admin", admin.clone()),
    ] {
        let response = server.with_session("GET", AUTH_CONFIG, &cookie)?;
        assert_eq!(response.status, 200, "{role}: {}", response.body);
        let config = response.json()?;
        assert_eq!(config, expected, "{role}");
        assert!(
            !response.body.contains(&client_secret),
            "{role}: the client secret is not shown"
        );
        assert!(
            !response.body.contains(&password),
            "{role}: the bootstrap password is not shown"
        );
    }

    server
        .get(AUTH_CONFIG)?
        .assert_unauthenticated("no session")?;
    // There is no API to change the auth configuration.
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let cookie = format!("{}={admin}", crate::blackbox::auth::COOKIE);
        let response = server.send(
            method,
            AUTH_CONFIG,
            &[("Cookie", &cookie), ("Content-Type", "application/json")],
            "{}",
        )?;
        assert_eq!(response.status, 405, "{method}: {}", response.body);
        assert_eq!(response.error()?.0, "method_not_allowed", "{method}");
    }
    drop(server);

    // A public client has no secret, so the view has no `client_secret`.
    store.settings.serve_env = oidc_env(issuer, None);
    let public = store.settings.serve()?;
    let response = public.with_session("GET", AUTH_CONFIG, &admin)?;
    assert_eq!(response.status, 200, "public client: {}", response.body);
    let config = response.json()?;
    assert!(
        config["oidc"].get("client_secret").is_none(),
        "public client: {config}"
    );
    Ok(())
}
