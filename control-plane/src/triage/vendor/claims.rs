//! Reads what vendors say: the current claims about a finding, and the pages of documents and statements
//! with what each statement matches in the fleet now.

use std::collections::BTreeMap;

use armoury_httpapi::models::{self, VexMatchRule};
use sqlx::{AssertSqlSafe, FromRow, PgConnection};
use uuid::Uuid;

use super::{
    super::{Package, vex::product::Artifact},
    Error, Product, Triage,
    matching::{Candidate, Place, current},
    purl::Purl,
    rows::{DOCUMENT, STATEMENT, Said, Stored, fleet, products, time},
};
use crate::{
    enrichment::records::IN_SCOPE,
    httpapi::cursor::{decode, encode},
};

#[derive(FromRow)]
struct Named {
    #[sqlx(flatten)]
    said: Said,
    #[sqlx(flatten)]
    document: Stored,
}

/// The current claims about the finding of `vulnerability_id` in `package`, whose aliases of every place
/// are `aliases`: by vendor, then the newest first. Equal claims about several places are one.
pub async fn claims(
    sql: &mut PgConnection,
    vulnerability_id: &str,
    package: &Package,
    aliases: &[String],
) -> Result<Vec<models::VendorClaim>, Error> {
    // A document that another one replaced says nothing any more.
    let named: Vec<Named> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {STATEMENT}, {DOCUMENT} FROM triage.vex_statements s \
         JOIN triage.vex_documents d ON d.id = s.document_id WHERE s.ids && $1 \
         AND NOT EXISTS (SELECT 1 FROM triage.vex_documents n WHERE n.supersedes = d.id) \
         ORDER BY d.entry_seq, s.position"
    )))
    .bind(aliases)
    .fetch_all(&mut *sql)
    .await?;
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let said: Vec<&Said> = named.iter().map(|one| &one.said).collect();
    let products = products(&mut *sql, &said).await?;
    let candidates: Vec<Candidate> = named
        .iter()
        .zip(products)
        .map(|(one, products)| Candidate {
            vendor: one.document.vendor.clone(),
            stated_us: one.said.stated_us,
            entry_seq: one.document.entry_seq,
            position: one.said.position,
            products,
        })
        .collect();
    let places = places(sql, vulnerability_id, package).await?;
    let mut claims: Vec<models::VendorClaim> = Vec::new();
    for ((at, rule), count) in current(&candidates, &places) {
        let Some(one) = named.get(at) else { continue };
        let mut claim = one.claim(rule)?;
        // Many documents have one statement for each product: the reader sees what they say one time.
        let same = claims.iter_mut().find(|known| {
            claim.places = known.places;
            **known == claim
        });
        if let Some(known) = same {
            known.places += count;
        } else {
            claim.places = count;
            claims.push(claim);
        }
    }
    claims.sort_by(|a, b| {
        (&a.vendor, b.stated_at, a.rule, b.places).cmp(&(&b.vendor, a.stated_at, b.rule, a.places))
    });
    Ok(claims)
}

impl Named {
    /// The claim, without its places.
    fn claim(&self, rule: VexMatchRule) -> Result<models::VendorClaim, Error> {
        let said = self.said.clone();
        let mut claim = models::VendorClaim::new(
            self.document.vendor.clone(),
            said.status.parse().map_err(Error::Value)?,
            said.stated_status,
            said.ids.into_iter().next().unwrap_or_default(),
            time(said.stated_us)?,
            self.document.clone().model()?,
            rule,
            0,
        );
        claim.justification = said.justification;
        claim.text = said.said;
        Ok(claim)
    }
}

/// The pieces of software in scope that have the finding, each with the purls of its copies.
async fn places(
    sql: &mut PgConnection,
    vulnerability_id: &str,
    package: &Package,
) -> Result<Vec<Place>, Error> {
    #[derive(FromRow)]
    struct Row {
        #[sqlx(flatten)]
        artifact: Artifact,
        purls: Vec<String>,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT a.id AS artifact_id, a.artifact_type, a.repository, a.digest, a.ecosystem, \
         a.version, c.url, array_remove(array_agg(DISTINCT f.purl), NULL) AS purls \
         FROM scan.findings f JOIN inventory.artifacts a ON a.id = f.artifact_id \
         JOIN inventory.connections c ON c.id = a.connection_id WHERE {IN_SCOPE} \
         AND f.vulnerability_id = $1 AND f.package_type = $2 AND f.package_name = $3 \
         AND f.package_version = $4 GROUP BY a.id, c.url"
    )))
    .bind(vulnerability_id)
    .bind(&package.package_type)
    .bind(&package.package_name)
    .bind(&package.package_version)
    .fetch_all(sql)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Place {
                software: row.artifact.try_into()?,
                packages: row
                    .purls
                    .iter()
                    .filter_map(|text| Purl::parse(text))
                    .collect(),
            })
        })
        .collect()
}

/// The names of a statement's products that a page shows.
const SHOWN: usize = 10;

impl Triage {
    /// One page of the documents, the newest import first; None for a cursor that this list did not give.
    pub(super) async fn documents(
        &self,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Option<models::VexDocumentList>, Error> {
        let Ok(before) = cursor.map(|text| decode::<i64>(text).ok_or(())).transpose() else {
            return Ok(None);
        };
        let mut transaction = self.pool.begin().await?;
        let total = sqlx::query_scalar("SELECT count(*) FROM triage.vex_documents")
            .fetch_one(&mut *transaction)
            .await?;
        let rows: Vec<Stored> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {DOCUMENT} FROM triage.vex_documents d \
             WHERE $1::bigint IS NULL OR d.entry_seq < $1 ORDER BY d.entry_seq DESC LIMIT $2"
        )))
        .bind(before)
        .bind(i64::from(limit))
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        let mut page = models::Page::new(total);
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| encode(&row.entry_seq));
        }
        let items = rows
            .into_iter()
            .map(Stored::model)
            .collect::<Result<_, _>>()?;
        Ok(Some(models::VexDocumentList::new(items, page)))
    }

    /// One page of a document's statements, in its order; the inner None is a foreign cursor, and the
    /// outer one is no such document.
    pub(super) async fn statements(
        &self,
        document: Uuid,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<Option<Option<models::VexStatementList>>, Error> {
        let mut connection = self.pool.acquire().await?;
        let total: Option<i32> =
            sqlx::query_scalar("SELECT statement_count FROM triage.vex_documents WHERE id = $1")
                .bind(document)
                .fetch_optional(&mut *connection)
                .await?;
        let Some(total) = total else {
            return Ok(None);
        };
        let Ok(after) = cursor.map(|text| decode::<i32>(text).ok_or(())).transpose() else {
            return Ok(Some(None));
        };
        let rows: Vec<Said> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {STATEMENT} FROM triage.vex_statements s WHERE s.document_id = $1 \
             AND ($2::integer IS NULL OR s.position > $2) ORDER BY s.position LIMIT $3"
        )))
        .bind(document)
        .bind(after)
        .bind(i64::from(limit))
        .fetch_all(&mut *connection)
        .await?;
        let products = products(&mut connection, &rows.iter().collect::<Vec<_>>()).await?;
        let fleet = fleet(&mut connection, products.iter().flatten()).await?;
        let mut page = models::Page::new(i64::from(total));
        if rows.len() == limit as usize {
            page.next_cursor = rows.last().and_then(|row| encode(&row.position));
        }
        let items = rows
            .into_iter()
            .zip(&products)
            .map(|(said, products)| {
                let mut by_rule = BTreeMap::new();
                for rule in fleet.matches(products.iter()).into_values() {
                    *by_rule.entry(rule).or_insert(0) += 1;
                }
                statement(said, products, by_rule)
            })
            .collect::<Result<_, _>>()?;
        Ok(Some(Some(models::VexStatementList::new(items, page))))
    }
}

fn statement(
    said: Said,
    products: &[Product],
    by_rule: BTreeMap<VexMatchRule, i64>,
) -> Result<models::VexStatement, Error> {
    let mut ids = said.ids.into_iter();
    let shown = products.iter().take(SHOWN).map(|product| {
        let mut shown = models::VexProduct::new(product.name.clone());
        shown.component = product.part.as_ref().map(|(name, _)| name.clone());
        shown
    });
    let mut statement = models::VexStatement::new(
        ids.next().unwrap_or_default(),
        ids.collect(),
        said.status.parse().map_err(Error::Value)?,
        said.stated_status,
        time(said.stated_us)?,
        shown.collect(),
        i64::try_from(products.len()).unwrap_or(i64::MAX),
        by_rule
            .into_iter()
            .map(|(rule, software)| models::VexMatch::new(rule, software))
            .collect(),
    );
    statement.justification = said.justification;
    statement.text = said.said;
    Ok(statement)
}
