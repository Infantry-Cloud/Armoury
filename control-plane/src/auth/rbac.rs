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

use super::{Auth, Claims, Error, middleware::refuse, session::COOKIE};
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
            return refuse(request, method_not_allowed(&allowed.join(","))).await;
        }
        tracing::error!(method = %request.method(), path, "the route has no RBAC policy; the request is refused");
        return refuse(request, forbidden()).await;
    };
    // NOTE: without the caller layer the request counts as anonymous (fail closed).
    let caller = request
        .extensions()
        .get::<Caller>()
        .copied()
        .unwrap_or(Caller::Anonymous);
    let answer = match decide(policy, caller, &rbac.settings) {
        Decision::Allow => return next.run(request).await,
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
    };
    refuse(request, answer).await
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
mod tests;
