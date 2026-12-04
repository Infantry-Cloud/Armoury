//! Server-side sessions: random IDs in the cookie, their SHA-256 in `public.sessions`.

use std::time::Duration;

use sha2::{Digest, Sha256};
use sqlx::PgPool;

/// The session cookie (the `session` security scheme in `api/openapi.yaml`).
pub const COOKIE: &str = "armoury_session";
const ID_BYTES: usize = 32;

/// The Helm values `global.auth.session`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetimes {
    pub idle_timeout: Duration,
    pub max_lifetime: Duration,
}

/// A session ID: 32 bytes from the OS RNG, hex-encoded in the cookie. Never logged.
pub struct SessionId([u8; ID_BYTES]);

impl SessionId {
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; ID_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// The ID in a cookie value; `None` unless it is exactly 64 hex characters.
    pub fn parse(value: &str) -> Option<Self> {
        let mut bytes = [0; ID_BYTES];
        hex::decode_to_slice(value, &mut bytes).ok()?;
        Some(Self(bytes))
    }

    /// The primary key of the session row.
    pub fn hash(&self) -> IdHash {
        IdHash(Sha256::digest(self.0).into())
    }

    /// `Set-Cookie` for a new session; `Secure` in every environment.
    pub fn set_cookie(&self, lifetimes: Lifetimes) -> String {
        cookie(&hex::encode(self.0), lifetimes.max_lifetime.as_secs())
    }
}

/// `Set-Cookie` that removes the session cookie.
pub fn clear_cookie() -> String {
    cookie("", 0)
}

fn cookie(value: &str, max_age: u64) -> String {
    format!("{COOKIE}={value}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={max_age}")
}

/// SHA-256 of a session ID.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IdHash([u8; 32]);

impl std::fmt::Debug for IdHash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("IdHash(..)")
    }
}

/// Stores a new session and removes the ones that have expired.
pub async fn create(
    pool: &PgPool,
    id: IdHash,
    user_id: &str,
    username: &str,
    role: &str,
    lifetimes: Lifetimes,
) -> sqlx::Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "DELETE FROM public.sessions \
         WHERE expires_at <= now() OR last_seen_at <= now() - make_interval(secs => $1)",
    )
    .bind(lifetimes.idle_timeout.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO public.sessions (id_hash, user_id, username, role, expires_at) \
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
    )
    .bind(id.0.as_slice())
    .bind(user_id)
    .bind(username)
    .bind(role)
    .bind(lifetimes.max_lifetime.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The user ID, username and role of a live session, which now counts as used; `None` when it
/// is unknown, idle for longer than the idle timeout, or past its maximum lifetime.
pub async fn touch(
    pool: &PgPool,
    id: IdHash,
    lifetimes: Lifetimes,
) -> sqlx::Result<Option<(String, String, String)>> {
    sqlx::query_as(
        "UPDATE public.sessions SET last_seen_at = now() \
         WHERE id_hash = $1 AND expires_at > now() \
         AND last_seen_at > now() - make_interval(secs => $2) \
         RETURNING user_id, username, role",
    )
    .bind(id.0.as_slice())
    .bind(lifetimes.idle_timeout.as_secs_f64())
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: IdHash) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM public.sessions WHERE id_hash = $1")
        .bind(id.0.as_slice())
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIFETIMES: Lifetimes = Lifetimes {
        idle_timeout: Duration::from_secs(8 * 3600),
        max_lifetime: Duration::from_secs(24 * 3600),
    };

    #[test]
    fn the_cookie_is_secure_http_only_strict_and_lives_for_the_maximum_lifetime() {
        let id = SessionId::generate().unwrap();
        let header = id.set_cookie(LIFETIMES);
        let (pair, attributes) = header.split_once("; ").unwrap();
        let value = pair.strip_prefix("armoury_session=").unwrap();
        assert_eq!(value.len(), 64);
        assert!(SessionId::parse(value).is_some_and(|parsed| parsed.hash() == id.hash()));
        assert_eq!(
            attributes,
            "HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=86400"
        );
        assert_eq!(
            clear_cookie(),
            "armoury_session=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0"
        );
    }

    #[test]
    fn ids_are_random_and_only_64_hex_characters_parse() {
        let (first, second) = (
            SessionId::generate().unwrap(),
            SessionId::generate().unwrap(),
        );
        assert_ne!(first.hash(), second.hash());
        assert!(SessionId::parse(&"a".repeat(63)).is_none());
        assert!(SessionId::parse(&"a".repeat(66)).is_none());
        assert!(SessionId::parse(&"g".repeat(64)).is_none());
        assert!(SessionId::parse("").is_none());
    }

    #[test]
    fn the_row_key_is_the_sha256_of_the_raw_id() {
        let id = SessionId::parse(&"00".repeat(32)).unwrap();
        // sha256 of 32 zero bytes.
        let expected = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";
        assert_eq!(hex::encode(id.hash().0), expected);
    }
}
