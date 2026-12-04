//! Auth capability: the bootstrap admin, OIDC sign-in, rate limits, server-side sessions and RBAC.

mod api;
mod oidc;
mod rate_limit;
pub mod rbac;
mod session;

use std::{
    net::IpAddr,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use armoury_httpapi::models::{FinishOidcSignInQueryParams, Role, SignIn as SignInBody};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use validator::Validate;

pub use api::Claims;
pub use oidc::{Redirect, clear_flow_cookie};
use rate_limit::Limiter;
pub use rate_limit::Limits;
use session::{IdHash, SessionId};
pub use session::{Lifetimes, clear_cookie};

use crate::postgres::parse_timeout;

/// The bootstrap admin has a fixed user ID; OIDC users get `<issuer>#<sub>`.
const BOOTSTRAP_ADMIN_ID: &str = "bootstrap-admin";

/// The message of every refused sign-in over a limit, by username or by address.
pub const TOO_MANY_ATTEMPTS: &str = "Too many sign-in attempts. Try again later.";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not set or empty; the chart reads it from the bootstrap admin Secret")]
    MissingPassword(&'static str),
    #[error("{name} {value:?} is not a positive duration like 30s, 15m or 8h")]
    InvalidDuration { name: &'static str, value: String },
    #[error("{name} {value:?} is not a positive whole number")]
    InvalidCount { name: &'static str, value: String },
    #[error(
        "the bootstrap admin username or password cannot sign in: too long, an HTML tag or a final line break"
    )]
    UnusableCredential,
    #[error("{name} {reason}")]
    InvalidOidcSetting { name: &'static str, reason: String },
    #[error("the OIDC HTTP client: {0}")]
    IdpClient(reqwest::Error),
    #[error("the RBAC policy table is not valid: {0}")]
    PolicyTable(serde_json::Error),
    #[error("RBAC policy {0}")]
    InvalidPolicy(String),
    #[error("no randomness from the operating system: {0}")]
    Random(getrandom::Error),
    #[error("session store: {0}")]
    Sql(#[from] sqlx::Error),
}

/// The settings of `armoury serve`; the credential is kept only as SHA-256 digests.
pub struct Config {
    username: String,
    username_digest: [u8; 32],
    password_digest: [u8; 32],
    pub lifetimes: Lifetimes,
    pub limits: Limits,
    pub oidc: Option<oidc::Config>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Config")
            .field("username", &self.username)
            .field("lifetimes", &self.lifetimes)
            .field("limits", &self.limits)
            .field("oidc", &self.oidc)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// `ARMOURY_BOOTSTRAP_ADMIN_*`, `ARMOURY_SESSION_*`, `ARMOURY_SIGN_IN_*` and `ARMOURY_OIDC_*`;
    /// unset values take the Helm defaults, except the password, which is required.
    pub fn from_env() -> Result<Self, Error> {
        let password = setting("ARMOURY_BOOTSTRAP_ADMIN_PASSWORD")
            .ok_or(Error::MissingPassword("ARMOURY_BOOTSTRAP_ADMIN_PASSWORD"))?;
        let username =
            setting("ARMOURY_BOOTSTRAP_ADMIN_USERNAME").unwrap_or_else(|| "admin".to_owned());
        check_usable(&username, &password)?;
        let oidc = oidc::Config::from_env()?;
        Ok(Self::new(
            username,
            &password,
            Lifetimes {
                idle_timeout: duration("ARMOURY_SESSION_IDLE_TIMEOUT", "8h")?,
                max_lifetime: duration("ARMOURY_SESSION_MAX_LIFETIME", "24h")?,
            },
            Limits {
                username_failures: count("ARMOURY_SIGN_IN_USERNAME_FAILURES", 5)?,
                username_window: duration("ARMOURY_SIGN_IN_USERNAME_WINDOW", "15m")?,
                username_block: duration("ARMOURY_SIGN_IN_USERNAME_BLOCK", "15m")?,
                address_attempts: count("ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS", 20)?,
                address_window: duration("ARMOURY_SIGN_IN_ADDRESS_WINDOW", "15m")?,
            },
        )
        .with_oidc(oidc))
    }

    pub fn new(username: String, password: &str, lifetimes: Lifetimes, limits: Limits) -> Self {
        Self {
            username_digest: digest(&username),
            password_digest: digest(password),
            username,
            lifetimes,
            limits,
            oidc: None,
        }
    }

    pub fn with_oidc(self, oidc: Option<oidc::Config>) -> Self {
        Self { oidc, ..self }
    }

    /// Both parts are always checked, each in constant time, so the timing reveals neither.
    fn credentials_match(&self, username: &str, password: &str) -> bool {
        let username_matches = same_digest(&digest(username), &self.username_digest);
        let password_matches = same_digest(&digest(password), &self.password_digest);
        username_matches & password_matches
    }
}

/// A credential that the `SignIn` validation refuses, or that ends in a line break, can never sign in.
fn check_usable(username: &str, password: &str) -> Result<(), Error> {
    let sign_in = SignInBody::new(username.to_owned(), password.to_owned());
    let line_break = |text: &str| text.ends_with(['\n', '\r']);
    if sign_in.validate().is_err() || line_break(username) || line_break(password) {
        return Err(Error::UnusableCredential);
    }
    Ok(())
}

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn duration(name: &'static str, default: &str) -> Result<Duration, Error> {
    let value = setting(name).unwrap_or_else(|| default.to_owned());
    parse_timeout(&value)
        .filter(|duration| !duration.is_zero())
        .ok_or(Error::InvalidDuration { name, value })
}

fn count(name: &'static str, default: usize) -> Result<usize, Error> {
    let Some(value) = setting(name) else {
        return Ok(default);
    };
    value
        .parse()
        .ok()
        .filter(|count| *count > 0)
        .ok_or(Error::InvalidCount { name, value })
}

fn digest(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// Compares every byte without an early exit.
fn same_digest(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let difference = left
        .iter()
        .zip(right)
        .fold(0_u8, |difference, (left, right)| {
            difference | (left ^ right)
        });
    std::hint::black_box(difference) == 0
}

/// The result of one sign-in attempt that passed the address limit.
pub enum SignIn {
    /// A new session: the `Set-Cookie` value and the user.
    Created {
        set_cookie: String,
        claims: Claims,
    },
    InvalidCredentials,
    TooManyAttempts,
}

/// The auth state that `main.rs` builds once and the HTTP layer shares.
#[derive(Clone, Debug)]
pub struct Auth {
    config: Arc<Config>,
    pool: PgPool,
    limiter: Arc<Mutex<Limiter>>,
    oidc: Option<Arc<oidc::Oidc>>,
}

impl Auth {
    pub fn new(config: Config, pool: PgPool) -> Result<Self, Error> {
        let limiter = Limiter::new(config.limits);
        let oidc = config.oidc.clone().map(oidc::Oidc::new).transpose()?;
        Ok(Self {
            config: Arc::new(config),
            pool,
            limiter: Arc::new(Mutex::new(limiter)),
            oidc: oidc.map(Arc::new),
        })
    }

    pub fn oidc_enabled(&self) -> bool {
        self.oidc.is_some()
    }

    fn limiter(&self) -> std::sync::MutexGuard<'_, Limiter> {
        // NOTE: the limiter holds no invariant that a panic could break half-way.
        self.limiter.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts one sign-in attempt from `address`; false when the address limit refuses it.
    pub fn admit_address(&self, address: IpAddr) -> bool {
        self.limiter().admit_address(address, Instant::now())
    }

    /// Checks the bootstrap admin credential under the username limit and creates a session.
    /// The caller's span carries the source address; logs never hold a credential.
    pub async fn sign_in(&self, username: &str, password: &str) -> Result<SignIn, Error> {
        let now = Instant::now();
        {
            // One guard for check, compare and record, so parallel attempts cannot pass the block.
            let mut limiter = self.limiter();
            if limiter.username_blocked(username, now) {
                tracing::warn!(
                    username,
                    outcome = "too_many_attempts",
                    "sign-in refused: the username is blocked"
                );
                return Ok(SignIn::TooManyAttempts);
            }
            if !self.config.credentials_match(username, password) {
                limiter.record_failure(username, now);
                tracing::warn!(username, outcome = "invalid_credentials", "sign-in refused");
                return Ok(SignIn::InvalidCredentials);
            }
            limiter.record_success(username);
        }

        let (id, set_cookie) = self
            .create_session(BOOTSTRAP_ADMIN_ID, username, Role::Admin)
            .await?;
        Ok(SignIn::Created {
            set_cookie,
            claims: Claims {
                id,
                user_id: BOOTSTRAP_ADMIN_ID.to_owned(),
                username: username.to_owned(),
                role: Role::Admin,
            },
        })
    }

    /// Stores a new session and gives its row key and `Set-Cookie`.
    async fn create_session(
        &self,
        user_id: &str,
        username: &str,
        role: Role,
    ) -> Result<(IdHash, String), Error> {
        let id = SessionId::generate().map_err(Error::Random)?;
        let lifetimes = self.config.lifetimes;
        session::create(
            &self.pool,
            id.hash(),
            user_id,
            username,
            &role.to_string(),
            lifetimes,
        )
        .await?;
        tracing::info!(user_id, username, %role, outcome = "signed_in", "signed in");
        Ok((id.hash(), id.set_cookie(lifetimes)))
    }

    /// The redirect to the IdP; `None` when OIDC is off.
    pub async fn start_oidc(&self) -> Option<Redirect> {
        Some(self.oidc.as_ref()?.start().await)
    }

    /// Finishes an OIDC sign-in with a session, or refuses it; `None` when OIDC is off.
    pub async fn finish_oidc(
        &self,
        query: &FinishOidcSignInQueryParams,
        flow_cookie: Option<&str>,
    ) -> Option<Redirect> {
        let identity = match self.oidc.as_ref()?.finish(query, flow_cookie).await {
            Ok(identity) => identity,
            Err(code) => return Some(Redirect::refused(code)),
        };
        let created = self
            .create_session(&identity.user_id, &identity.username, identity.role)
            .await;
        Some(match created {
            Ok((_, set_cookie)) => Redirect {
                location: "/".to_owned(),
                set_cookie: Some(set_cookie),
            },
            Err(error) => {
                tracing::error!(%error, username = identity.username, "OIDC sign-in failed");
                Redirect::refused(oidc::OIDC_FAILED)
            }
        })
    }

    /// The user of a live session cookie. A store error counts as no session (fail closed).
    pub async fn session(&self, cookie: &str) -> Option<Claims> {
        let id = SessionId::parse(cookie)?.hash();
        match session::touch(&self.pool, id, self.config.lifetimes).await {
            Ok(Some((user_id, username, role))) => {
                let claims = Claims::new(id, user_id, username, &role);
                if claims.is_none() {
                    tracing::error!(
                        role,
                        "a session row has an unknown role; the request is refused"
                    );
                }
                claims
            }
            Ok(None) => None,
            Err(error) => {
                tracing::error!(%error, "session lookup failed; the request is refused");
                None
            }
        }
    }

    pub async fn sign_out(&self, claims: &Claims) -> Result<(), Error> {
        session::delete(&self.pool, claims.id).await?;
        tracing::info!(
            username = claims.username,
            outcome = "signed_out",
            "signed out"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::new(
            "admin".to_owned(),
            "correct horse",
            Lifetimes {
                idle_timeout: Duration::from_secs(1),
                max_lifetime: Duration::from_secs(2),
            },
            Limits {
                username_failures: 5,
                username_window: Duration::from_secs(1),
                username_block: Duration::from_secs(1),
                address_attempts: 20,
                address_window: Duration::from_secs(1),
            },
        )
    }

    #[test]
    fn only_the_right_username_and_password_together_match() {
        let config = config();
        assert!(config.credentials_match("admin", "correct horse"));
        assert!(!config.credentials_match("admin", "correct horsf"));
        assert!(!config.credentials_match("admim", "correct horse"));
        assert!(!config.credentials_match("Admin", "correct horse"));
        assert!(!config.credentials_match("", ""));
    }

    #[test]
    fn a_credential_that_can_never_sign_in_is_refused_at_start() {
        assert!(check_usable("admin", "Abc123xyz").is_ok());
        for (username, password) in [
            ("admin", "has<b>tag"),
            ("admin", "secret\n"),
            ("admin\r", "secret"),
            (&*"u".repeat(257), "secret"),
            ("admin", &*"p".repeat(1025)),
        ] {
            assert!(check_usable(username, password).is_err(), "{username:?}");
        }
    }

    #[test]
    fn digests_compare_every_byte() {
        let base = digest("x");
        assert!(same_digest(&base, &base));
        for index in [0, 15, 31] {
            let mut other = base;
            other[index] ^= 1;
            assert!(!same_digest(&base, &other), "byte {index}");
        }
    }

    #[test]
    fn debug_output_holds_no_credential() {
        let shown = format!("{:?}", config());
        assert!(!shown.contains("correct horse") && !shown.contains("digest"));
    }
}
