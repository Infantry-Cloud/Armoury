//! The bootstrap admin credential: the username as a SHA-256 digest, the password as an Argon2id hash.

use argon2::{Algorithm, Argon2, Params, RECOMMENDED_SALT_LEN, Version};
use armoury_httpapi::models::SignIn as SignInBody;
use validator::Validate;

use super::{Error, digest, same_digest};

/// The credential of `armoury serve`; the password text is not kept.
pub struct Credential {
    pub(super) username: String,
    username_digest: [u8; 32],
    salt: [u8; RECOMMENDED_SALT_LEN],
    password_hash: [u8; 32],
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

impl Credential {
    /// Hashes the password one time, with a new random salt for each process.
    pub fn new(username: String, password: &str) -> Result<Self, Error> {
        let mut salt = [0; RECOMMENDED_SALT_LEN];
        getrandom::fill(&mut salt).map_err(Error::Random)?;
        Ok(Self {
            username_digest: digest(&username),
            password_hash: password_hash(password, &salt)?,
            salt,
            username,
        })
    }

    /// Both parts are always checked, each in constant time, so the timing reveals neither.
    // NOTE: one call takes 19 MiB and some CPU time; `Auth::sign_in` runs one call at a time.
    pub fn matches(&self, username: &str, password: &str) -> Result<bool, Error> {
        let username_matches = same_digest(&digest(username), &self.username_digest);
        let password_matches =
            same_digest(&password_hash(password, &self.salt)?, &self.password_hash);
        Ok(username_matches & password_matches)
    }
}

/// Argon2id with the OWASP minimum cost (19 MiB, 2 passes, 1 lane), which the crate has as its default.
fn password_hash(password: &str, salt: &[u8; RECOMMENDED_SALT_LEN]) -> Result<[u8; 32], Error> {
    let mut hash = [0; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::DEFAULT)
        .hash_password_into(password.as_bytes(), salt, &mut hash)
        .map_err(Error::PasswordHash)?;
    Ok(hash)
}

/// A credential that the `SignIn` validation refuses, or that ends in a line break, can never sign in.
pub fn check_usable(username: &str, password: &str) -> Result<(), Error> {
    let sign_in = SignInBody::new(username.to_owned(), password.to_owned());
    let line_break = |text: &str| text.ends_with(['\n', '\r']);
    if sign_in.validate().is_err() || line_break(username) || line_break(password) {
        return Err(Error::UnusableCredential);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const USERNAME: &str = "admin";

    /// A random value, so no test holds a credential literal.
    fn secret() -> String {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        hex::encode(bytes)
    }

    #[test]
    fn only_the_right_username_and_password_together_match() {
        let (password, other) = (secret(), secret());
        let credential = Credential::new(USERNAME.to_owned(), &password).unwrap();
        // Hex has no `x`, so this differs from the password in its last character only.
        let near_miss = format!("{}x", &password[..password.len() - 1]);
        for (case, username, candidate, right) in [
            ("the credential", USERNAME, &password, true),
            (
                "one changed password character",
                USERNAME,
                &near_miss,
                false,
            ),
            ("another password", USERNAME, &other, false),
            ("one changed username character", "admim", &password, false),
            ("the username in another case", "Admin", &password, false),
            ("an empty credential", "", &String::new(), false),
        ] {
            let matches = credential.matches(username, candidate).unwrap();
            assert_eq!(matches, right, "{case}");
        }
    }

    #[test]
    fn each_process_hashes_the_password_with_its_own_salt() {
        let password = secret();
        let first = Credential::new(USERNAME.to_owned(), &password).unwrap();
        let second = Credential::new(USERNAME.to_owned(), &password).unwrap();
        assert_ne!(first.salt, second.salt);
        // A plain digest of the same password gives the same value twice.
        assert_ne!(first.password_hash, second.password_hash);
    }

    #[test]
    fn a_credential_that_can_never_sign_in_is_refused_at_start() {
        let password = secret();
        assert!(check_usable(USERNAME, &password).is_ok());
        for (case, username, candidate) in [
            (
                "an HTML tag",
                USERNAME.to_owned(),
                format!("{password}<b>tag"),
            ),
            (
                "a final line feed",
                USERNAME.to_owned(),
                format!("{password}\n"),
            ),
            (
                "a final carriage return",
                format!("{USERNAME}\r"),
                password.clone(),
            ),
            ("a long username", "u".repeat(257), password.clone()),
            ("a long password", USERNAME.to_owned(), "p".repeat(1025)),
        ] {
            assert!(check_usable(&username, &candidate).is_err(), "{case}");
        }
    }

    #[test]
    fn debug_output_holds_no_credential() {
        let password = secret();
        let credential = Credential::new(USERNAME.to_owned(), &password).unwrap();
        let shown = format!("{credential:?}");
        assert!(!shown.contains(&password) && !shown.contains("hash") && !shown.contains("salt"));
    }
}
