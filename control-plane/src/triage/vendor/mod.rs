//! Vendor VEX (FR15): imports a vendor's document, matches its statements on exact identifiers and gives
//! the current claims about a finding. Display-only: architecture.md "Vendor VEX" has the rules.

pub mod api;
mod claims;
mod cyclonedx;
mod fields;
mod matching;
mod openvex;
mod purl;
mod rows;
mod store;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use armoury_httpapi::models::{self, VendorStatus, VexFormat};
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use super::{Error, Triage};
use crate::{auth::Claims, blob, evidence::Person};
pub use claims::claims;
use fields::Text;
use purl::Purl;

/// Why a document is refused, for the person who sent it.
#[derive(Debug, PartialEq, Eq)]
struct Invalid(String);

/// A vendor's document in either format, checked.
#[derive(Debug)]
struct Document {
    format: VexFormat,
    vendor: String,
    /// The document's own ID.
    document_id: Option<String>,
    version: i64,
    issued_at: Option<Timestamp>,
    statements: Vec<Statement>,
}

#[derive(Debug)]
struct Statement {
    /// Every ID that it names, the main one first.
    ids: Vec<String>,
    status: VendorStatus,
    /// The vendor's own word.
    stated_status: String,
    justification: Option<String>,
    text: Option<String>,
    stated_at: Option<Timestamp>,
    products: Vec<Product>,
}

/// What a statement is about: a piece of software or a package, or one component of it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Product {
    name: String,
    identity: Identity,
    /// The name and the identifiers of the component.
    part: Option<(String, Identity)>,
}

/// The exact identifiers of a product; none of them: it can match nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Identity {
    /// SHA-256 digests in hex.
    digests: Vec<String>,
    purls: Vec<Purl>,
    /// It names a digest or a hash, also one that Armoury does not compare.
    hashed: bool,
}

impl Identity {
    /// From the IDs that the vendor gives, the SHA-256 hash and whether there is a hash of any kind.
    fn new<'a>(ids: impl Iterator<Item = &'a str>, sha256: Option<&str>, hashed: bool) -> Self {
        let mut identity = Self {
            digests: sha256.and_then(hex_digest).into_iter().collect(),
            purls: Vec::new(),
            hashed,
        };
        for id in ids {
            let purl = Purl::parse(id);
            let of_purl = purl.as_ref().and_then(|purl| digest(purl.version()?));
            let ending = || digest(id.rsplit_once('@')?.1);
            if let Some(digest) = of_purl.or_else(ending) {
                identity.hashed = true;
                add_new(&mut identity.digests, digest);
            }
            if let Some(purl) = purl {
                add_new(&mut identity.purls, purl);
            }
        }
        identity
    }

    /// Gives each purl without a version this one.
    fn complete(&mut self, version: &str) {
        for purl in &mut self.purls {
            if !purl.has_version() {
                *purl = purl.in_version(version);
                if let Some(digest) = digest(version) {
                    self.hashed = true;
                    add_new(&mut self.digests, digest);
                }
            }
        }
    }

    /// Whether it can match anything.
    fn is_exact(&self) -> bool {
        !self.digests.is_empty() || !self.purls.is_empty()
    }

    /// The same packages in another version, which the digests and hashes are not of.
    fn in_version(&self, version: &str) -> Self {
        let ids: Vec<String> = self
            .purls
            .iter()
            .map(|purl| purl.in_version(version).to_string())
            .collect();
        Self::new(ids.iter().map(String::as_str), None, false)
    }
}

/// The hex of a `sha256:<hex>` text.
fn digest(text: &str) -> Option<String> {
    hex_digest(text.strip_prefix("sha256:")?)
}

fn hex_digest(text: &str) -> Option<String> {
    let valid = text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    valid.then(|| text.to_ascii_lowercase())
}

fn add_new<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// The formats and versions that Armoury reads.
const OPENVEX: &str = "https://openvex.dev/ns/v0.2.0";
const CYCLONEDX: [&str; 3] = ["1.4", "1.5", "1.6"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    #[serde(rename = "@context", default)]
    context: Value,
    #[serde(default)]
    bom_format: Value,
    #[serde(default)]
    spec_version: Value,
}

/// The document in `bytes`, whole; the reason names the place that is wrong.
fn parse(bytes: &[u8]) -> Result<Document, Invalid> {
    let unknown = "The document is neither OpenVEX 0.2.0 nor CycloneDX 1.4 to 1.6.";
    let fields::Object(head) =
        serde_json::from_slice::<fields::Object<Head>>(bytes).map_err(|error| {
            if error.is_data() {
                Invalid(unknown.to_owned())
            } else {
                Invalid(format!("The document is not JSON: {error}"))
            }
        })?;
    let document = if head.context == OPENVEX {
        openvex::document(bytes)?
    } else if head.bom_format == "CycloneDX"
        && CYCLONEDX
            .iter()
            .any(|version| head.spec_version == *version)
    {
        cyclonedx::document(bytes)?
    } else {
        return Err(Invalid(unknown.to_owned()));
    };
    if document.statements.is_empty() {
        return Err(Invalid("The document has no statement.".to_owned()));
    }
    Ok(document)
}

/// The most statements and products of a document together: their rows are written under the ledger's
/// chain lock, and each read of a finding compares those about its vulnerability.
const MAX_ROWS: usize = 50_000;

/// Refuses a document with too many `rows`, before they are made.
fn bounded(rows: usize) -> Result<(), Invalid> {
    if rows > MAX_ROWS {
        return Err(Invalid(
            "The document has more than 50,000 statements and products. Split it into several documents."
                .to_owned(),
        ));
    }
    Ok(())
}

/// The fields of one format; an error has the path to the wrong one.
fn read<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, Invalid> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let fields::Object(source) =
        serde_path_to_error::deserialize::<_, fields::Object<T>>(&mut json)
            .map_err(|error| Invalid(error.to_string()))?;
    Ok(source)
}

/// The first name that is there: who made the claims.
fn vendor(names: impl IntoIterator<Item = Option<Text>>) -> Result<String, Invalid> {
    let name = names
        .into_iter()
        .flatten()
        .map(|name| name.0.trim().to_owned())
        .find(|name| !name.is_empty())
        .ok_or_else(|| {
            Invalid("The document names no author, so nobody makes its statements.".to_owned())
        })?;
    if name.chars().count() > 500 {
        return Err(Invalid(
            "The author's name has more than 500 characters.".to_owned(),
        ));
    }
    Ok(name)
}

/// Each ID one time, in the order given.
fn distinct(ids: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    ids.filter(|id| seen.insert(id.clone())).collect()
}

/// What became of a document that was sent.
enum Imported {
    Stored(models::VexDocumentImport),
    Invalid(String),
    /// A stored version is as new, or has the same bytes; nothing is stored.
    NotNewer,
}

impl Triage {
    /// Stores the document in `bytes` with its ledger entry; its object goes first.
    async fn import(&self, bytes: Vec<u8>, author: &Claims) -> Result<Imported, Error> {
        // Its own thread: up to 10 MiB of JSON would hold the requests of this worker.
        let read = tokio::task::spawn_blocking(move || (parse(&bytes), bytes));
        let (parsed, bytes) = read.await?;
        let document = match parsed {
            Ok(document) => document,
            Err(Invalid(reason)) => return Ok(Imported::Invalid(reason)),
        };
        let digest = blob::content_key(&bytes).replace('/', ":");
        // Before the object too, so that a refused document leaves none. NOTE: a document that loses a race,
        // or whose rows fail, leaves its object, which nothing names and another import uses again.
        let mut connection = self.pool.acquire().await?;
        let place = store::place(&mut connection, &document, &digest).await?;
        drop(connection);
        if place.is_none() {
            return Ok(Imported::NotNewer);
        }
        self.blob.put_content(bytes).await?;
        let person = Person::of(author);
        let stored = store::insert(&self.pool, &document, &digest, &person).await?;
        Ok(stored.map_or(Imported::NotNewer, Imported::Stored))
    }
}
