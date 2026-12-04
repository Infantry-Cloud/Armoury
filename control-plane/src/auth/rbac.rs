//! Role-based access: the policy table that `gen:api` derives from `api/openapi.yaml`, and its middleware.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use armoury_httpapi::models::Role;
use axum::{
    extract::{MatchedPath, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use http::{
    HeaderValue, Method, StatusCode,
    header::{ALLOW, AUTHORIZATION},
};
use serde::Deserialize;

use super::{Auth, Claims, Error, session::COOKIE};
use crate::httpapi::envelope;

/// One operation's access rule: an entry of `generated/operations.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Policy {
    pub method: String,
    pub path: String,
    pub operation_id: String,
    pub role: Role,
    pub public: bool,
    pub role_setting: Option<String>,
    pub ci_token: bool,
}

/// Every policy, keyed by method and route template (`/api/v1/things/{id}`, as axum matches it).
#[derive(Debug)]
pub struct Policies(HashMap<(Method, String), Policy>);

impl Policies {
    /// The policy table of this build, checked at start.
    pub fn generated() -> Result<Self, Error> {
        let table: Vec<Policy> = serde_json::from_str(include_str!("generated/operations.json"))
            .map_err(Error::PolicyTable)?;
        Self::new(table)
    }

    pub fn new(table: Vec<Policy>) -> Result<Self, Error> {
        let mut policies = HashMap::new();
        let mut ids = HashSet::new();
        for policy in table {
            let invalid =
                |reason: &str| Error::InvalidPolicy(format!("{}: {reason}", policy.operation_id));
            let method = Method::from_bytes(policy.method.as_bytes())
                .map_err(|_| invalid("unknown method"))?;
            if policy.public && policy.role != Role::Auditor {
                return Err(invalid("a public operation declares auditor"));
            }
            if policy
                .role_setting
                .as_ref()
                .is_some_and(|setting| setting.trim().is_empty())
            {
                return Err(invalid("an empty x-armoury-role-setting"));
            }
            if !ids.insert(policy.operation_id.clone()) {
                return Err(invalid("a second policy with this operation ID"));
            }
            let key = (method, policy.path.clone());
            if policies.contains_key(&key) {
                return Err(invalid("a second policy for this method and path"));
            }
            policies.insert(key, policy);
        }
        Ok(Self(policies))
    }

    /// The policy of a matched route; a HEAD request follows its GET operation.
    fn get(&self, method: &Method, path: &str) -> Option<&Policy> {
        let method = if method == Method::HEAD {
            &Method::GET
        } else {
            method
        };
        self.0.get(&(method.clone(), path.to_owned()))
    }

    /// The methods of a route template, as `Allow` lists them; empty for an unknown template.
    fn allowed_methods(&self, path: &str) -> Vec<&str> {
        let mut methods: Vec<&str> = self
            .0
            .keys()
            .filter(|(_, template)| template == path)
            .map(|(method, _)| method.as_str())
            .collect();
        if methods.contains(&"GET") {
            methods.push("HEAD");
        }
        methods.sort_unstable();
        methods
    }
}

/// The `x-armoury-role-setting` switches; a setting that is missing counts as false.
#[derive(Clone, Debug, Default)]
pub struct RoleSettings(HashMap<String, bool>);

impl RoleSettings {
    #[cfg(test)]
    pub fn new(settings: impl IntoIterator<Item = (String, bool)>) -> Self {
        Self(settings.into_iter().collect())
    }

    fn enabled(&self, name: &str) -> bool {
        self.0.get(name).copied().unwrap_or(false)
    }
}

/// Who sent a request. A CI token (`Authorization: Bearer`) is never a user, even with a cookie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    Anonymous,
    User(Role),
    /// A verified CI token; only the route test makes one until Story 11.1.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(Story 11.1): token verification makes it")
    )]
    CiToken,
    /// A Bearer request whose token is not verified.
    UnverifiedCiToken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Unauthenticated,
    Forbidden,
}

/// admin > analyst > auditor.
fn rank(role: Role) -> u8 {
    match role {
        Role::Auditor => 0,
        Role::Analyst => 1,
        Role::Admin => 2,
    }
}

fn next_lower(role: Role) -> Role {
    match role {
        Role::Admin => Role::Analyst,
        Role::Analyst | Role::Auditor => Role::Auditor,
    }
}

/// The lowest role that the policy admits under the current settings.
fn lowest_role(policy: &Policy, settings: &RoleSettings) -> Role {
    match &policy.role_setting {
        Some(setting) if settings.enabled(setting) => next_lower(policy.role),
        _ => policy.role,
    }
}

pub fn decide(policy: &Policy, caller: Caller, settings: &RoleSettings) -> Decision {
    match caller {
        Caller::CiToken if policy.ci_token => Decision::Allow,
        Caller::UnverifiedCiToken if policy.ci_token => Decision::Unauthenticated,
        Caller::CiToken | Caller::UnverifiedCiToken => Decision::Forbidden,
        Caller::Anonymous if policy.public => Decision::Allow,
        Caller::Anonymous => Decision::Unauthenticated,
        Caller::User(role) if rank(role) >= rank(lowest_role(policy, settings)) => Decision::Allow,
        Caller::User(_) => Decision::Forbidden,
    }
}

/// The state of [`authorize`].
#[derive(Clone, Debug)]
pub struct Rbac {
    policies: Arc<Policies>,
    settings: Arc<RoleSettings>,
}

impl Rbac {
    pub fn new(policies: Policies, settings: RoleSettings) -> Self {
        Self {
            policies: Arc::new(policies),
            settings: Arc::new(settings),
        }
    }
}

/// True when any `Authorization` value has the `Bearer` scheme, with or without a token.
fn has_bearer(headers: &http::HeaderMap) -> bool {
    headers.get_all(AUTHORIZATION).iter().any(|value| {
        let value = value.as_bytes();
        let scheme = value.split(|byte| *byte == b' ').next().unwrap_or_default();
        scheme.eq_ignore_ascii_case(b"bearer")
    })
}

/// A Bearer request is a CI-token caller, also with a session; else the session gives the role.
fn caller_of(bearer: bool, session: Option<&Claims>) -> Caller {
    match (bearer, session) {
        // TODO(Story 11.1): verify the token and give `Caller::CiToken`.
        (true, _) => Caller::UnverifiedCiToken,
        (false, Some(claims)) => Caller::User(claims.role),
        (false, None) => Caller::Anonymous,
    }
}

/// Route layer: puts the [`Caller`] of the request in its extensions for [`authorize`].
// ponytail: the generated handler reads the session again (two reads per request). Upgrade path: a per-request cache.
pub async fn resolve_caller(
    State(auth): State<Auth>,
    mut request: Request,
    next: Next,
) -> Response {
    let bearer = has_bearer(request.headers());
    let cookie = CookieJar::from_headers(request.headers())
        .get(COOKIE)
        .map(|cookie| cookie.value().to_owned());
    let session = match cookie {
        Some(value) if !bearer => auth.session(&value).await,
        _ => None,
    };
    request
        .extensions_mut()
        .insert(caller_of(bearer, session.as_ref()));
    if let Some(claims) = session {
        // For the "access refused" log line of `authorize`.
        request.extensions_mut().insert(claims);
    }
    next.run(request).await
}

/// Route layer: enforces the policy of the matched route; a route without one is refused.
pub async fn authorize(State(rbac): State<Rbac>, request: Request, next: Next) -> Response {
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned());
    let path = path.unwrap_or_default();
    let Some(policy) = rbac.policies.get(request.method(), &path) else {
        // NOTE: route layers also wrap the 405 fallback, so another method of a known route is answered here.
        let allowed = rbac.policies.allowed_methods(&path);
        if !allowed.is_empty() {
            return method_not_allowed(&allowed.join(","));
        }
        tracing::error!(method = %request.method(), path, "the route has no RBAC policy; the request is refused");
        return forbidden();
    };
    // NOTE: without the caller layer the request counts as anonymous (fail closed).
    let caller = request
        .extensions()
        .get::<Caller>()
        .copied()
        .unwrap_or(Caller::Anonymous);
    match decide(policy, caller, &rbac.settings) {
        Decision::Allow => next.run(request).await,
        Decision::Unauthenticated if caller == Caller::UnverifiedCiToken => envelope(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "The CI token is not valid.",
        ),
        Decision::Unauthenticated => envelope(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "Sign in to continue.",
        ),
        Decision::Forbidden => {
            let username = request
                .extensions()
                .get::<Claims>()
                .map(|claims| claims.username.as_str());
            tracing::info!(
                operation = policy.operation_id,
                ?caller,
                username,
                outcome = "forbidden",
                "access refused"
            );
            match caller {
                Caller::CiToken | Caller::UnverifiedCiToken => envelope(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "This operation does not accept a CI token.",
                ),
                Caller::Anonymous | Caller::User(_) => forbidden(),
            }
        }
    }
}

/// A bare 405 with `Allow`; `httpapi` adds the envelope as for the router's own 405.
fn method_not_allowed(allow: &str) -> Response {
    let mut response = StatusCode::METHOD_NOT_ALLOWED.into_response();
    if let Ok(allow) = HeaderValue::from_str(allow) {
        response.headers_mut().insert(ALLOW, allow);
    }
    response
}

fn forbidden() -> Response {
    envelope(
        StatusCode::FORBIDDEN,
        "forbidden",
        "Your role does not allow this action.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(role: Role, public: bool, role_setting: Option<&str>, ci_token: bool) -> Policy {
        Policy {
            method: "GET".to_owned(),
            path: "/api/v1/things".to_owned(),
            operation_id: "getThings".to_owned(),
            role,
            public,
            role_setting: role_setting.map(str::to_owned),
            ci_token,
        }
    }

    #[test]
    fn decide_follows_the_role_order_the_setting_and_the_ci_token_mark() {
        use Decision::{Allow, Forbidden, Unauthenticated};
        let (admin, analyst, auditor) = (
            Caller::User(Role::Admin),
            Caller::User(Role::Analyst),
            Caller::User(Role::Auditor),
        );
        let on = RoleSettings::new([("lower".to_owned(), true)]);
        let off = RoleSettings::new([("lower".to_owned(), false)]);
        let missing = RoleSettings::default();
        let public = policy(Role::Auditor, true, None, false);
        let admin_only = policy(Role::Admin, false, None, false);
        let analyst_only = policy(Role::Analyst, false, None, false);
        let analyst_setting = policy(Role::Analyst, false, Some("lower"), false);
        let admin_setting = policy(Role::Admin, false, Some("lower"), false);
        let ci = policy(Role::Analyst, false, None, true);
        for (policy, caller, settings, expected) in [
            (&public, Caller::Anonymous, &missing, Allow),
            (&public, auditor, &missing, Allow),
            (&public, Caller::CiToken, &missing, Forbidden),
            (&admin_only, Caller::Anonymous, &missing, Unauthenticated),
            (&admin_only, auditor, &missing, Forbidden),
            (&admin_only, analyst, &missing, Forbidden),
            (&admin_only, admin, &missing, Allow),
            (&admin_only, Caller::CiToken, &missing, Forbidden),
            (&analyst_only, auditor, &missing, Forbidden),
            (&analyst_only, analyst, &missing, Allow),
            (&analyst_only, admin, &missing, Allow),
            (&analyst_setting, auditor, &on, Allow),
            (&analyst_setting, auditor, &off, Forbidden),
            (&analyst_setting, auditor, &missing, Forbidden),
            (&admin_setting, analyst, &on, Allow),
            (&admin_setting, auditor, &on, Forbidden),
            (&ci, Caller::CiToken, &missing, Allow),
            (&ci, Caller::UnverifiedCiToken, &missing, Unauthenticated),
            (&admin_only, Caller::UnverifiedCiToken, &missing, Forbidden),
            (&public, Caller::UnverifiedCiToken, &missing, Forbidden),
            (&ci, auditor, &missing, Forbidden),
            (&ci, Caller::Anonymous, &missing, Unauthenticated),
        ] {
            assert_eq!(
                decide(policy, caller, settings),
                expected,
                "{} as {caller:?}",
                policy.operation_id
            );
        }
    }

    #[test]
    fn the_generated_table_is_valid_and_broken_tables_are_refused() {
        let policies = Policies::generated().unwrap();
        assert!(policies.get(&Method::GET, "/api/v1/me").is_some());
        assert!(policies.get(&Method::HEAD, "/api/v1/me").is_some());
        assert!(policies.get(&Method::POST, "/api/v1/me").is_none());
        assert_eq!(policies.allowed_methods("/api/v1/me"), ["GET", "HEAD"]);
        assert_eq!(policies.allowed_methods("/api/v1/sessions"), ["POST"]);
        assert!(policies.allowed_methods("/api/v1/unknown").is_empty());

        let valid = policy(Role::Admin, false, None, false);
        let mut other = valid.clone();
        other.operation_id = "other".to_owned();
        for (table, what) in [
            (vec![policy(Role::Admin, true, None, false)], "public admin"),
            (
                vec![policy(Role::Admin, false, Some(" "), false)],
                "empty setting",
            ),
            (vec![valid.clone(), valid.clone()], "duplicate ID"),
            (vec![valid.clone(), other], "duplicate route"),
            (
                vec![Policy {
                    method: "GE T".to_owned(),
                    ..valid.clone()
                }],
                "bad method",
            ),
        ] {
            assert!(Policies::new(table).is_err(), "{what}");
        }
        assert!(Policies::new(vec![valid]).is_ok());
        let unknown_role = r#"[{"method":"GET","path":"/x","operation_id":"x","role":"root","public":false,"role_setting":null,"ci_token":false}]"#;
        assert!(serde_json::from_str::<Vec<Policy>>(unknown_role).is_err());
    }

    #[test]
    fn the_caller_takes_the_role_of_its_session_and_a_bearer_request_is_never_a_user() {
        let id = super::super::session::SessionId::generate().unwrap().hash();
        for role in [Role::Admin, Role::Analyst, Role::Auditor] {
            let claims = Claims::new(
                id,
                "test#ana".to_owned(),
                "ana".to_owned(),
                &role.to_string(),
            )
            .unwrap();
            assert_eq!(caller_of(false, Some(&claims)), Caller::User(role));
            assert_eq!(caller_of(true, Some(&claims)), Caller::UnverifiedCiToken);
        }
        assert_eq!(caller_of(false, None), Caller::Anonymous);
        assert_eq!(caller_of(true, None), Caller::UnverifiedCiToken);
    }

    #[test]
    fn every_bearer_authorization_value_makes_a_ci_token_caller() {
        for (values, expected) in [
            (vec!["Bearer x"], true),
            (vec!["bearer x"], true),
            (vec!["Bearer"], true),
            (vec!["Basic YTpi", "Bearer x"], true),
            (vec!["Basic YTpi"], false),
            (vec!["Bearerx"], false),
            (vec![], false),
        ] {
            let mut headers = http::HeaderMap::new();
            for value in &values {
                headers.append(AUTHORIZATION, HeaderValue::from_static(value));
            }
            assert_eq!(has_bearer(&headers), expected, "{values:?}");
        }
    }
}
