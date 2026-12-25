//! Inserts a vendor's document with its ledger entry, its statements and their products.

use armoury_httpapi::models::{self, VexMatchRule};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, FromRow, PgConnection, PgPool};
use uuid::Uuid;

use super::{
    Document, Error, Identity, Product,
    rows::{DOCUMENT, Stored, fleet},
};
use crate::evidence::{self, Person};

/// The document that a new one replaces, by its ID and its ledger entry.
#[derive(Debug, FromRow)]
pub struct Earlier {
    id: Uuid,
    entry_id: Uuid,
    version: i64,
    issued_us: Option<i64>,
}

/// Where a document goes: `Some(None)` is a new one, and None is one that is not newer.
pub async fn place(
    sql: &mut PgConnection,
    document: &Document,
    digest: &str,
) -> sqlx::Result<Option<Option<Earlier>>> {
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM triage.vex_documents WHERE digest = $1)")
            .bind(digest)
            .fetch_one(&mut *sql)
            .await?;
    if known {
        return Ok(None);
    }
    let earlier: Option<Earlier> = sqlx::query_as(
        "SELECT id, entry_id, version, \
         floor(extract(epoch FROM issued_at) * 1000000)::bigint AS issued_us \
         FROM triage.vex_documents d WHERE vendor = $1 AND document_id = $2 \
         AND NOT EXISTS (SELECT 1 FROM triage.vex_documents n WHERE n.supersedes = d.id)",
    )
    .bind(&document.vendor)
    .bind(&document.document_id)
    .fetch_optional(sql)
    .await?;
    let issued = document.issued_at.map(|time| time.as_microsecond());
    let newer = earlier.as_ref().is_none_or(|earlier| {
        let later = issued.zip(earlier.issued_us);
        document.version > earlier.version
            || (document.version == earlier.version && later.is_some_and(|(new, old)| new > old))
    });
    Ok(newer.then_some(earlier))
}

/// Inserts the document with its entry in one transaction; None when a newer one came first.
pub async fn insert(
    pool: &PgPool,
    document: &Document,
    digest: &str,
    person: &Person,
) -> Result<Option<models::VexDocumentImport>, Error> {
    let mut transaction = pool.begin().await?;
    // NOTE: before the chain lock, as it can read much of the fleet.
    let products = document.statements.iter().flat_map(|one| &one.products);
    let fleet = fleet(&mut transaction, products).await?;
    let mut by_rule = [0_i64; RULES.len()];
    for statement in &document.statements {
        let rule = fleet.matches(statement.products.iter()).into_values().min();
        for (known, count) in RULES.iter().zip(&mut by_rule) {
            *count += i64::from(rule == Some(*known));
        }
    }
    evidence::hold_chain(&mut transaction).await?;
    let Some(earlier) = place(&mut transaction, document, digest).await? else {
        return Ok(None);
    };
    let id = Uuid::now_v7();
    let [by_digest, with_version, without_version] = by_rule;
    let fact = evidence::Fact {
        entry_type: "triage.vendor_vex_imported",
        subject: format!("vex_document:{id}"),
        payload: json!({
            "vendor": document.vendor,
            "format": document.format,
            "document_id": document.document_id,
            "version": document.version,
            "issued_at": document.issued_at,
            "statements": document.statements.len(),
            "matched": {
                "image_digest": by_digest,
                "purl_with_version": with_version,
                "purl_without_version": without_version,
            },
            "user_name": person.name,
        }),
        payload_digest: Some(digest.to_owned()),
        tool_versions: json!({}),
        actor: &person.actor,
    };
    let superseded = earlier.as_ref().map(|earlier| earlier.entry_id);
    let entry = evidence::append_superseding(&mut transaction, &fact, superseded).await?;
    let stored: Stored = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO triage.vex_documents AS d (id, entry_id, entry_seq, vendor, format, \
         document_id, version, issued_at, digest, statement_count, imported_by, user_name, \
         imported_at, supersedes) \
         SELECT $1, l.id, l.seq, $3, $4, $5, $6, 'epoch'::timestamptz + $7 * interval '1 microsecond', \
         $8, $9, $10, $11, l.recorded_at, $12 FROM evidence.ledger l WHERE l.id = $2 \
         RETURNING {DOCUMENT}"
    )))
    .bind(id)
    .bind(entry)
    .bind(&document.vendor)
    .bind(document.format.to_string())
    .bind(&document.document_id)
    .bind(document.version)
    .bind(document.issued_at.map(|time| time.as_microsecond()))
    .bind(digest)
    .bind(i32::try_from(document.statements.len()).unwrap_or(i32::MAX))
    .bind(&person.actor)
    .bind(&person.name)
    .bind(earlier.map(|earlier| earlier.id))
    .fetch_one(&mut *transaction)
    .await?;
    insert_statements(&mut transaction, id, document).await?;
    transaction.commit().await?;
    Ok(Some(models::VexDocumentImport::new(
        stored.model()?,
        by_rule.iter().sum(),
    )))
}

/// The rules in the order of the ledger entry's counts.
const RULES: [VexMatchRule; 3] = [
    VexMatchRule::ImageDigest,
    VexMatchRule::PurlWithVersion,
    VexMatchRule::PurlWithoutVersion,
];
/// The rows of one insert.
const CHUNK: usize = 1000;

async fn insert_statements(
    sql: &mut PgConnection,
    id: Uuid,
    document: &Document,
) -> sqlx::Result<()> {
    let statements: Vec<Value> = (0..)
        .zip(&document.statements)
        .map(|(position, said): (i32, _)| {
            json!({ "position": position, "ids": said.ids, "status": said.status,
                "stated_status": said.stated_status, "justification": said.justification,
                "said": said.text,
                "stated_us": said.stated_at.map(|time| time.as_microsecond()) })
        })
        .collect();
    for rows in statements.chunks(CHUNK) {
        sqlx::query(
            "INSERT INTO triage.vex_statements (document_id, position, ids, status, stated_status, \
             justification, said, stated_at) \
             SELECT d.id, s.position, s.ids, s.status, s.stated_status, s.justification, s.said, \
             least(coalesce('epoch'::timestamptz + s.stated_us * interval '1 microsecond', \
             d.issued_at), d.imported_at) FROM triage.vex_documents d CROSS JOIN jsonb_to_recordset($2::jsonb) \
             AS s (position integer, ids text[], status text, stated_status text, \
             justification text, said text, stated_us bigint) WHERE d.id = $1",
        )
        .bind(id)
        .bind(json!(rows).to_string())
        .execute(&mut *sql)
        .await?;
    }
    let texts = |identity: &Identity| -> Vec<String> {
        identity.purls.iter().map(ToString::to_string).collect()
    };
    let products: Vec<(i32, i32, &Product)> = (0..)
        .zip(&document.statements)
        .flat_map(|(statement, said)| {
            (0..)
                .zip(&said.products)
                .map(move |(position, product)| (statement, position, product))
        })
        .collect();
    for rows in products.chunks(CHUNK) {
        let rows: Vec<Value> = rows
            .iter()
            .map(|(statement, position, product)| {
                let part = product.part.as_ref();
                json!({ "statement": statement, "position": position, "name": product.name,
                    "digests": product.identity.digests, "purls": texts(&product.identity),
                    "hashed": product.identity.hashed, "part_name": part.map(|(name, _)| name),
                    "part_purls": part.map(|(_, identity)| texts(identity)),
                    "part_hashed": part.map(|(_, identity)| identity.hashed) })
            })
            .collect();
        sqlx::query(
            "INSERT INTO triage.vex_products (document_id, statement, position, name, digests, \
             purls, hashed, part_name, part_purls, part_hashed) SELECT $1, p.* \
             FROM jsonb_to_recordset($2::jsonb) AS p (statement integer, position integer, \
             name text, digests text[], purls text[], hashed boolean, part_name text, \
             part_purls text[], part_hashed boolean)",
        )
        .bind(id)
        .bind(json!(rows).to_string())
        .execute(&mut *sql)
        .await?;
    }
    Ok(())
}
