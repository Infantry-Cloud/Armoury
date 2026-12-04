//! OIDC settings from `ARMOURY_OIDC_*` (Helm values `global.auth.oidc`) and the claim-to-role mapping.

use std::net::IpAddr;

use armoury_httpapi::models::Role;
use openidconnect::{
    IssuerUrl, RedirectUrl,
    url::{Host, Url},
};
use serde::Deserialize;
use serde_json::Value;

use super::super::{Error, setting};

/// `ARMOURY_OIDC_ROLES`: the claim values of each role (Helm value `global.auth.oidc.roles`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RoleMapping {
    #[serde(default)]
    pub admin: Vec<String>,
    #[serde(default)]
    pub analyst: Vec<String>,
    #[serde(default)]
    pub auditor: Vec<String>,
}

impl RoleMapping {
    /// The highest role that one of the values maps to.
    pub fn role_for(&self, values: &[&str]) -> Option<Role> {
        [
            (Role::Admin, &self.admin),
            (Role::Analyst, &self.analyst),
            (Role::Auditor, &self.auditor),
        ]
        .into_iter()
        .find(|(_, mapped)| values.iter().any(|value| mapped.iter().any(|m| m == value)))
        .map(|(role, _)| role)
    }
}

/// The OIDC settings; present only when `ARMOURY_OIDC_ISSUER` is set.
#[derive(Clone)]
pub struct Config {
    pub issuer: IssuerUrl,
    pub client_id: String,
    pub(super) client_secret: Option<String>,
    pub redirect_url: RedirectUrl,
    pub scopes: Vec<String>,
    pub username_claim: String,
    pub role_claim: String,
    pub roles: RoleMapping,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Config")
            .field("issuer", &self.issuer.as_str())
            .field("client_id", &self.client_id)
            .field("confidential", &self.client_secret.is_some())
            .finish_non_exhaustive()
    }
}

fn invalid(name: &'static str, reason: impl Into<String>) -> Error {
    Error::InvalidOidcSetting {
        name,
        reason: reason.into(),
    }
}

impl Config {
    /// `ARMOURY_OIDC_*`; `None` when the issuer is unset. Optional values take the Helm defaults.
    pub fn from_env() -> Result<Option<Self>, Error> {
        Self::from_lookup(setting)
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, Error> {
        let Some(issuer) = get("ARMOURY_OIDC_ISSUER") else {
            return Ok(None);
        };
        // NOTE: a value from a file often ends in a line break, and the IdP then matches nothing.
        for name in [
            "ARMOURY_OIDC_ISSUER",
            "ARMOURY_OIDC_CLIENT_ID",
            "ARMOURY_OIDC_CLIENT_SECRET",
            "ARMOURY_OIDC_REDIRECT_URL",
        ] {
            if get(name).is_some_and(|value| value.ends_with(['\n', '\r'])) {
                return Err(invalid(name, "ends in a line break"));
            }
        }
        let issuer = check_issuer(&issuer)?;
        let client_id = get("ARMOURY_OIDC_CLIENT_ID")
            .ok_or_else(|| invalid("ARMOURY_OIDC_CLIENT_ID", "is required with an issuer"))?;
        let redirect = get("ARMOURY_OIDC_REDIRECT_URL")
            .ok_or_else(|| invalid("ARMOURY_OIDC_REDIRECT_URL", "is required with an issuer"))?;
        check_https("ARMOURY_OIDC_REDIRECT_URL", &redirect)?;
        let redirect_url = RedirectUrl::new(redirect.clone()).map_err(|_| {
            invalid(
                "ARMOURY_OIDC_REDIRECT_URL",
                format!("{redirect:?} is not a URL"),
            )
        })?;
        let scopes: Vec<String> = get("ARMOURY_OIDC_SCOPES")
            .unwrap_or_else(|| "openid profile email".to_owned())
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let roles: RoleMapping = match get("ARMOURY_OIDC_ROLES") {
            Some(json) => serde_json::from_str(&json).map_err(|error| {
                invalid(
                    "ARMOURY_OIDC_ROLES",
                    format!("is not an object of admin, analyst and auditor to lists of claim values: {error}"),
                )
            })?,
            None => RoleMapping::default(),
        };
        // An empty value would give its role to every user whose role claim is an empty string.
        let blank = |values: &Vec<String>| values.iter().any(|value| value.trim().is_empty());
        if blank(&roles.admin) || blank(&roles.analyst) || blank(&roles.auditor) {
            return Err(invalid("ARMOURY_OIDC_ROLES", "holds an empty claim value"));
        }
        Ok(Some(Self {
            issuer,
            client_id,
            client_secret: get("ARMOURY_OIDC_CLIENT_SECRET"),
            redirect_url,
            scopes,
            username_claim: get("ARMOURY_OIDC_USERNAME_CLAIM")
                .unwrap_or_else(|| "preferred_username".to_owned()),
            role_claim: get("ARMOURY_OIDC_ROLE_CLAIM").unwrap_or_else(|| "groups".to_owned()),
            roles,
        }))
    }

    /// True for a confidential client; the secret itself never leaves the `oidc` module.
    pub fn has_client_secret(&self) -> bool {
        self.client_secret.is_some()
    }
}

fn check_issuer(value: &str) -> Result<IssuerUrl, Error> {
    check_https("ARMOURY_OIDC_ISSUER", value)?;
    IssuerUrl::new(value.to_owned())
        .map_err(|_| invalid("ARMOURY_OIDC_ISSUER", format!("{value:?} is not a URL")))
}

/// An `https` URL, or `http` on a loopback host only (tests).
fn check_https(name: &'static str, value: &str) -> Result<(), Error> {
    let refuse = || {
        invalid(
            name,
            format!("{value:?} is not an https URL (http is allowed only on a loopback host)"),
        )
    };
    let url = Url::parse(value).map_err(|_| refuse())?;
    let loopback = match url.host() {
        Some(Host::Ipv4(address)) => IpAddr::V4(address).is_loopback(),
        Some(Host::Ipv6(address)) => IpAddr::V6(address).is_loopback(),
        Some(Host::Domain(domain)) => domain == "localhost",
        None => false,
    };
    match url.scheme() {
        "https" if url.host().is_some() => Ok(()),
        "http" if loopback => Ok(()),
        _ => Err(refuse()),
    }
}

/// The strings of a claim that is a string or an array; anything else holds none.
pub(super) fn claim_values(claim: Option<&Value>) -> Vec<&str> {
    match claim {
        Some(Value::String(value)) => vec![value.as_str()],
        Some(Value::Array(values)) => values.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;

    fn lookup(overrides: &[(&str, Option<&str>)]) -> Result<Option<Config>, Error> {
        let mut env: HashMap<&str, Option<&str>> = [
            (
                "ARMOURY_OIDC_ISSUER",
                Some("https://idp.example.com/realms/a"),
            ),
            ("ARMOURY_OIDC_CLIENT_ID", Some("armoury")),
            ("ARMOURY_OIDC_CLIENT_SECRET", Some("s3cret-value")),
            (
                "ARMOURY_OIDC_REDIRECT_URL",
                Some("https://armoury.example.com/api/v1/auth/oidc/callback"),
            ),
        ]
        .into_iter()
        .collect();
        env.extend(overrides.iter().copied());
        Config::from_lookup(|name| env.get(name).copied().flatten().map(str::to_owned))
    }

    fn refused_variable(overrides: &[(&str, Option<&str>)]) -> String {
        let error = lookup(overrides).unwrap_err().to_string();
        assert!(!error.contains("s3cret-value"), "{error}");
        error
    }

    #[test]
    fn the_settings_take_the_helm_defaults_and_oidc_is_off_without_an_issuer() {
        assert!(lookup(&[("ARMOURY_OIDC_ISSUER", None)]).unwrap().is_none());
        let config = lookup(&[]).unwrap().unwrap();
        assert_eq!(config.scopes, ["openid", "profile", "email"]);
        assert_eq!(config.username_claim, "preferred_username");
        assert_eq!(config.role_claim, "groups");
        assert_eq!(config.roles, RoleMapping::default());
        assert!(config.has_client_secret());
        assert!(!format!("{config:?}").contains("s3cret-value"));

        let custom = lookup(&[
            ("ARMOURY_OIDC_SCOPES", Some("openid  groups")),
            ("ARMOURY_OIDC_USERNAME_CLAIM", Some("email")),
            ("ARMOURY_OIDC_ROLE_CLAIM", Some("roles")),
            ("ARMOURY_OIDC_ROLES", Some(r#"{"admin":["ops"]}"#)),
            ("ARMOURY_OIDC_CLIENT_SECRET", None),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(custom.scopes, ["openid", "groups"]);
        assert_eq!(custom.username_claim, "email");
        assert_eq!(custom.role_claim, "roles");
        assert_eq!(custom.roles.admin, ["ops"]);
        assert!(!custom.has_client_secret());
    }

    #[test]
    fn unusable_settings_are_refused_with_the_variable_name() {
        for (name, value) in [
            ("ARMOURY_OIDC_ISSUER", Some("http://idp.example.com")),
            ("ARMOURY_OIDC_ISSUER", Some("not a url")),
            ("ARMOURY_OIDC_ISSUER", Some("ftp://idp.example.com")),
            ("ARMOURY_OIDC_CLIENT_ID", None),
            ("ARMOURY_OIDC_REDIRECT_URL", None),
            ("ARMOURY_OIDC_REDIRECT_URL", Some("not a url")),
            (
                "ARMOURY_OIDC_REDIRECT_URL",
                Some("http://armoury.example.com/api/v1/auth/oidc/callback"),
            ),
            ("ARMOURY_OIDC_ROLES", Some("{not json")),
            ("ARMOURY_OIDC_ROLES", Some(r#"{"superuser":["x"]}"#)),
            ("ARMOURY_OIDC_ROLES", Some(r#"{"admin":["ops",""]}"#)),
            ("ARMOURY_OIDC_ROLES", Some(r#"{"auditor":[" "]}"#)),
            ("ARMOURY_OIDC_ISSUER", Some("https://idp.example.com\n")),
            ("ARMOURY_OIDC_CLIENT_ID", Some("armoury\r\n")),
            ("ARMOURY_OIDC_CLIENT_SECRET", Some("s3cret-value\n")),
            (
                "ARMOURY_OIDC_REDIRECT_URL",
                Some("https://armoury.example.com/api/v1/auth/oidc/callback\n"),
            ),
        ] {
            assert!(
                refused_variable(&[(name, value)]).contains(name),
                "{name}={value:?}"
            );
        }
    }

    #[test]
    fn an_http_issuer_is_accepted_only_on_a_loopback_host() {
        for issuer in [
            "http://127.0.0.1:8080",
            "http://[::1]:9000",
            "http://localhost/x",
        ] {
            assert!(check_issuer(issuer).is_ok(), "{issuer}");
        }
        for issuer in [
            "http://10.0.0.1",
            "http://idp.example.com",
            "http://127.0.0.1.example.com",
        ] {
            assert!(check_issuer(issuer).is_err(), "{issuer}");
        }
    }

    #[test]
    fn the_highest_mapped_role_wins_and_unmapped_values_get_none() {
        let roles: RoleMapping = serde_json::from_value(json!({
            "admin": ["admins"], "analyst": ["analysts", "sec"], "auditor": ["auditors"]
        }))
        .unwrap();
        for (claim, expected) in [
            (
                json!(["auditors", "analysts", "other"]),
                Some(Role::Analyst),
            ),
            (json!(["auditors", "admins"]), Some(Role::Admin)),
            (json!("sec"), Some(Role::Analyst)),
            (json!("auditors"), Some(Role::Auditor)),
            (json!(["contractors"]), None),
            (json!("Admins"), None),
            (json!([1, true, null]), None),
            (json!({ "admins": true }), None),
        ] {
            assert_eq!(
                roles.role_for(&claim_values(Some(&claim))),
                expected,
                "{claim}"
            );
        }
        assert_eq!(roles.role_for(&claim_values(None)), None, "absent claim");
    }
}
