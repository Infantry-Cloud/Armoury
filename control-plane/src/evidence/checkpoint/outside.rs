//! The copy outside the database: each checkpoint as two write-once objects under
//! `ledger/checkpoints/`, the signature first, so a statement object marks a complete checkpoint.

use super::{
    Seal,
    statement::{OUTSIDE, Sealed, Statement, Verified, outside_keys, verify_sealed},
};
use crate::{blob, evidence::Error};

/// The objects outside the database: every key, and the newest statement with its signature.
#[derive(Debug)]
pub struct Outside {
    pub keys: Vec<String>,
    pub newest: Option<Newest>,
}

/// The newest statement object as read, not yet verified.
#[derive(Debug)]
pub struct Newest {
    pub key: String,
    pub statement: Vec<u8>,
    pub signature: Option<Vec<u8>>,
}

const SIGNATURE_SUFFIX: &str = ".sigstore.json";

/// Lists the checkpoints and reads the newest one. A signature object without its statement is an
/// unfinished write. ponytail: lists every key each time; upgrade path: `start-after`.
pub async fn read(store: &blob::Store) -> Result<Outside, Error> {
    let keys = store.list_keys(OUTSIDE).await?;
    let newest_key = keys
        .iter()
        .filter(|key| key.ends_with(".json") && !key.ends_with(SIGNATURE_SUFFIX))
        .max()
        .cloned();
    let Some(key) = newest_key else {
        return Ok(Outside { keys, newest: None });
    };
    let statement = store
        .get_object(&key)
        .await?
        .ok_or_else(|| Error::Refused(format!("the object {key} was listed but cannot be read")))?;
    let signature_key = format!("{key}{SIGNATURE_SUFFIX}");
    let signature = store.get_object(&signature_key).await?;
    Ok(Outside {
        keys,
        newest: Some(Newest {
            key,
            statement,
            signature,
        }),
    })
}

impl Newest {
    /// The verified checkpoint, or None when it is no statement of its key signed by a trusted key.
    pub async fn verify(&self, seal: &Seal) -> Result<Option<Verified>, Error> {
        let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).ok();
        let sealed = text(&self.statement)
            .zip(self.signature.as_deref().and_then(text))
            .map(|(statement, signature)| Sealed {
                statement,
                signature,
            });
        let Ok(verified) = verify_sealed(seal, sealed).await? else {
            return Ok(None);
        };
        let at_its_key = verified.statement.outside_keys().0 == self.key;
        Ok(at_its_key.then_some(verified))
    }

    /// The `made_at` that the key names.
    pub fn made_at(&self) -> Option<&str> {
        self.key.strip_prefix(OUTSIDE)?.strip_suffix(".json")
    }
}

/// True when both objects of `statement` are listed in `keys`.
pub fn holds(keys: &[String], statement: &Statement) -> bool {
    let (statement_key, signature_key) = statement.outside_keys();
    keys.contains(&statement_key) && keys.contains(&signature_key)
}

/// Writes the signature object, then the statement object, each never replacing an object.
pub async fn write(store: &blob::Store, made_at: &str, sealed: &Sealed) -> Result<(), Error> {
    let (statement_key, signature_key) = outside_keys(made_at);
    store
        .put_once(&signature_key, sealed.signature.as_bytes())
        .await?;
    store
        .put_once(&statement_key, sealed.statement.as_bytes())
        .await?;
    Ok(())
}
