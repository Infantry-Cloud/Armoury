//! Keyring capability: envelope encryption of stored credentials under the master key (ARCH17).

use std::{fmt, sync::Arc};

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

/// The Secret value must carry at least this much entropy text; the chart generates 64 characters.
const MIN_SECRET_CHARS: usize = 32;
const DATA_KEY_BYTES: usize = 32;
/// How long a re-wrap after a master-key rotation waits before it tries again.
const REWRAP_RETRY: std::time::Duration = std::time::Duration::from_secs(10);

/// A table of sealed values: its select (`$1` the previous key ID) and its update (`$1` the record).
struct SealedTable {
    name: &'static str,
    select: &'static str,
    update: &'static str,
}

/// Every sealed value that a rotation re-wraps: connection credentials and the agent CA key.
const SEALED_TABLES: [SealedTable; 2] = [
    SealedTable {
        name: "inventory.connection_credentials",
        select: "SELECT connection_id, wrapped_key, ciphertext FROM inventory.connection_credentials \
                 WHERE key_id = $1 FOR UPDATE",
        update: "UPDATE inventory.connection_credentials SET key_id = $2, wrapped_key = $3 \
                 WHERE connection_id = $1",
    },
    SealedTable {
        name: "agentgw.authority",
        select: "SELECT id, wrapped_key, ciphertext FROM agentgw.authority WHERE key_id = $1 FOR UPDATE",
        update: "UPDATE agentgw.authority SET key_id = $2, wrapped_key = $3 WHERE id = $1",
    },
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not set; the chart reads it from the master key Secret")]
    Missing(&'static str),
    #[error("{0} is shorter than {MIN_SECRET_CHARS} characters")]
    TooShort(&'static str),
    #[error("the credential is sealed under the unknown master key {0}")]
    UnknownKey(String),
    #[error("the credential does not open: it belongs to another record or is damaged")]
    Unreadable,
    #[error("the operating system gave no randomness")]
    Random,
    #[error("key store: {0}")]
    Sql(#[from] sqlx::Error),
}

/// One credential as stored: the wrapped data key and the ciphertext, each `nonce || sealed || tag`.
#[derive(Clone, PartialEq, Eq)]
pub struct Sealed {
    pub key_id: String,
    pub wrapped_key: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

impl fmt::Debug for Sealed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Sealed")
            .field("key_id", &self.key_id)
            .finish_non_exhaustive()
    }
}

struct MasterKey {
    id: String,
    key: [u8; 32],
}

impl MasterKey {
    /// Key = SHA-256 of the Secret value; ID = 16 hex digits of SHA-256(`armoury-key-id:` || key).
    fn derive(name: &'static str, secret: &str) -> Result<Self, Error> {
        if secret.chars().count() < MIN_SECRET_CHARS {
            return Err(Error::TooShort(name));
        }
        let key: [u8; 32] = Sha256::digest(secret.as_bytes()).into();
        let mut label = Sha256::new();
        label.update(b"armoury-key-id:");
        label.update(key);
        let id = hex::encode(&label.finalize()[..8]);
        Ok(Self { id, key })
    }
}

/// The current master key and, during a rotation, the previous one; `Debug` shows key IDs only.
#[derive(Clone)]
pub struct MasterKeys {
    current: Arc<MasterKey>,
    previous: Option<Arc<MasterKey>>,
}

impl fmt::Debug for MasterKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MasterKeys")
            .field("current", &self.current.id)
            .field("previous", &self.previous.as_ref().map(|key| &key.id))
            .finish()
    }
}

impl MasterKeys {
    /// `ARMOURY_MASTER_KEY` (required) and `ARMOURY_PREVIOUS_MASTER_KEY` (a rotation).
    pub fn from_env() -> Result<Self, Error> {
        let read = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        let current = read("ARMOURY_MASTER_KEY").ok_or(Error::Missing("ARMOURY_MASTER_KEY"))?;
        Self::new(&current, read("ARMOURY_PREVIOUS_MASTER_KEY").as_deref())
    }

    pub fn new(current: &str, previous: Option<&str>) -> Result<Self, Error> {
        let current = MasterKey::derive("ARMOURY_MASTER_KEY", current)?;
        let previous = previous
            .map(|value| MasterKey::derive("ARMOURY_PREVIOUS_MASTER_KEY", value))
            .transpose()?
            .filter(|previous| previous.id != current.id);
        Ok(Self {
            current: Arc::new(current),
            previous: previous.map(Arc::new),
        })
    }

    pub fn current_id(&self) -> &str {
        &self.current.id
    }

    /// True during a rotation: a previous key is set and differs from the current one.
    pub fn rotating(&self) -> bool {
        self.previous.is_some()
    }

    /// Seals `plaintext` for the record `id` under a new random data key.
    pub fn seal(&self, id: Uuid, plaintext: &[u8]) -> Result<Sealed, Error> {
        let mut data_key = [0; DATA_KEY_BYTES];
        aws_lc_rs::rand::fill(&mut data_key).map_err(|_| Error::Random)?;
        Ok(Sealed {
            key_id: self.current.id.clone(),
            wrapped_key: seal_with(&self.current.key, id, &data_key)?,
            ciphertext: seal_with(&data_key, id, plaintext)?,
        })
    }

    /// Opens a credential of the record `id`; another record's ciphertext does not open.
    pub fn open(&self, id: Uuid, sealed: &Sealed) -> Result<Vec<u8>, Error> {
        let master = self.key(&sealed.key_id)?;
        let data_key = open_with(&master.key, id, &sealed.wrapped_key)?;
        open_with(&data_key, id, &sealed.ciphertext)
    }

    /// The same credential with its data key wrapped under the current key; `None` when it is.
    pub fn rewrap(&self, id: Uuid, sealed: &Sealed) -> Result<Option<Sealed>, Error> {
        if sealed.key_id == self.current.id {
            return Ok(None);
        }
        let master = self.key(&sealed.key_id)?;
        let data_key = open_with(&master.key, id, &sealed.wrapped_key)?;
        Ok(Some(Sealed {
            key_id: self.current.id.clone(),
            wrapped_key: seal_with(&self.current.key, id, &data_key)?,
            ciphertext: sealed.ciphertext.clone(),
        }))
    }

    /// At start: every data key of the previous key ID moves under the current key, in one transaction.
    pub async fn rewrap_previous(&self, pool: &PgPool) -> Result<u64, Error> {
        let Some(previous) = &self.previous else {
            return Ok(0);
        };
        let mut transaction = pool.begin().await?;
        let mut rewrapped = 0;
        for table in SEALED_TABLES {
            let rows: Vec<(Uuid, Vec<u8>, Vec<u8>)> = sqlx::query_as(table.select)
                .bind(&previous.id)
                .fetch_all(&mut *transaction)
                .await?;
            for (id, wrapped_key, ciphertext) in rows {
                let sealed = Sealed {
                    key_id: previous.id.clone(),
                    wrapped_key,
                    ciphertext,
                };
                // A damaged row stays as it is and reports its own error; the others still move.
                let Ok(Some(moved)) = self.rewrap(id, &sealed) else {
                    tracing::warn!(record = %id, table = table.name, "a sealed value does not open with the previous master key");
                    continue;
                };
                sqlx::query(table.update)
                    .bind(id)
                    .bind(&moved.key_id)
                    .bind(&moved.wrapped_key)
                    .execute(&mut *transaction)
                    .await?;
                rewrapped += 1;
            }
        }
        transaction.commit().await?;
        Ok(rewrapped)
    }

    /// `rewrap_previous`, tried again until the database answers; for a task spawned at start.
    pub async fn rewrap_previous_until_done(self, pool: PgPool) {
        loop {
            match self.rewrap_previous(&pool).await {
                Ok(rewrapped) => {
                    // NOTE: the rotation steps (chart README) wait for this line, also when nothing moved.
                    if self.rotating() {
                        tracing::info!(
                            rewrapped,
                            current = self.current_id(),
                            "credentials re-wrapped under the current master key"
                        );
                    }
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, "re-wrapping credentials failed; trying again");
                    tokio::time::sleep(REWRAP_RETRY).await;
                }
            }
        }
    }

    fn key(&self, key_id: &str) -> Result<&MasterKey, Error> {
        std::iter::once(&self.current)
            .chain(&self.previous)
            .find(|key| key.id == key_id)
            .map(AsRef::as_ref)
            .ok_or_else(|| Error::UnknownKey(key_id.to_owned()))
    }
}

/// AES-256-GCM with a random nonce; the AAD is the record ID, so a moved ciphertext fails.
fn seal_with(key: &[u8], id: Uuid, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
    let key = RandomizedNonceKey::new(&AES_256_GCM, key).map_err(|_| Error::Unreadable)?;
    let mut sealed = plaintext.to_vec();
    let nonce = key
        .seal_in_place_append_tag(Aad::from(id.as_bytes()), &mut sealed)
        .map_err(|_| Error::Random)?;
    let mut stored = nonce.as_ref().to_vec();
    stored.extend_from_slice(&sealed);
    Ok(stored)
}

fn open_with(key: &[u8], id: Uuid, stored: &[u8]) -> Result<Vec<u8>, Error> {
    let key = RandomizedNonceKey::new(&AES_256_GCM, key).map_err(|_| Error::Unreadable)?;
    let (nonce, sealed) = stored
        .split_at_checked(NONCE_LEN)
        .ok_or(Error::Unreadable)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| Error::Unreadable)?;
    let mut sealed = sealed.to_vec();
    let plaintext = key
        .open_in_place(nonce, Aad::from(id.as_bytes()), &mut sealed)
        .map_err(|_| Error::Unreadable)?;
    Ok(plaintext.to_vec())
}

#[cfg(test)]
mod tests;
