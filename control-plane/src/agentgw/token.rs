//! Enrollment tokens: `armoury-enroll-v1.<32 random bytes>.<SHA-256 of the CA public key>`.

use agent_proto::port::TOKEN_PREFIX as PREFIX;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

const RANDOM_BYTES: usize = 32;

/// A new token; `Debug` shows nothing, so the text never reaches a log line.
pub struct Token {
    random: [u8; RANDOM_BYTES],
}

impl std::fmt::Debug for Token {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Token(..)")
    }
}

impl Token {
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut random = [0; RANDOM_BYTES];
        getrandom::fill(&mut random)?;
        Ok(Self { random })
    }

    /// The text that the admin copies; shown one time, in the answer that creates it.
    pub fn text(&self, ca_fingerprint: &[u8; 32]) -> String {
        format!(
            "{PREFIX}.{}.{}",
            URL_SAFE_NO_PAD.encode(self.random),
            URL_SAFE_NO_PAD.encode(ca_fingerprint)
        )
    }

    /// The only form that the database holds.
    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.random).into()
    }
}

/// The hash of a presented token; `None` when its form or CA differs, which counts as unknown.
pub fn presented_hash(text: &str, ca_fingerprint: &[u8; 32]) -> Option<[u8; 32]> {
    let mut parts = text.split('.');
    let (Some(PREFIX), Some(random), Some(fingerprint), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let random: [u8; RANDOM_BYTES] = URL_SAFE_NO_PAD.decode(random).ok()?.try_into().ok()?;
    let fingerprint = URL_SAFE_NO_PAD.decode(fingerprint).ok()?;
    (fingerprint == ca_fingerprint).then(|| Sha256::digest(random).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_reads_back_only_in_its_own_form_and_ca() -> Result<(), getrandom::Error> {
        let ca = [7; 32];
        let token = Token::generate()?;
        let text = token.text(&ca);
        assert_eq!(presented_hash(&text, &ca), Some(token.hash()));
        assert_eq!(presented_hash(&text, &[8; 32]), None, "another CA");
        let short = text.rsplit_once('.').map(|(head, _)| head.to_owned());
        for other in [
            String::new(),
            text.replace("-v1.", "-v2."),
            short.unwrap_or_default(),
            format!("{text}.extra"),
        ] {
            assert_eq!(presented_hash(&other, &ca), None, "{other:?}");
        }
        Ok(())
    }
}
