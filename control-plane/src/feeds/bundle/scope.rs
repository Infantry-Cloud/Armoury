//! The scope manifest (architecture "Offline feed bundles", item 5): `bundle scope` exports it from the
//! air-gapped instance's database, and `bundle create` reads it strictly.

use std::{collections::BTreeSet, io::Write, path::Path};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::{
    Error,
    manifest::{FORMAT_VERSION, date, mode, now, plain, time, written},
};
use crate::enrichment::{
    OsvMode, OsvSettings,
    osv::{self, Exclusion, Query},
    records,
};

pub const SCOPE_FORMAT: &str = "armoury-bundle-scope";
/// A fleet scope of 100,000 packages is about 10 MB.
pub const SCOPE_LIMIT: u64 = 64 << 20;
const MAX_PACKAGES: usize = 250_000;
const MAX_IDS: usize = 250_000;

/// The scope manifest of `bundle scope`; `bundle create` reads it strictly.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub format: String,
    pub format_version: u32,
    pub created_at: String,
    pub osv_mode: String,
    pub cve_list_base: Option<String>,
    pub packages: Vec<PackageQuery>,
    pub vulnerability_ids: Vec<String>,
}

/// One OSV query, as the online fleet mode sends it (`osv::Query::json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageQuery {
    pub package: PackageRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purl: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecosystem: Option<String>,
}

/// Writes the scope manifest of this instance to `out`, else stdout: what the online OSV mode would
/// ask OSV for, and the CVE List version; nothing else (no credentials, hosts, purl qualifiers, and
/// in `ids` mode no package; in `fleet` mode no excluded package and not the exclusion list).
pub async fn export(pool: &PgPool, osv: &OsvSettings, out: Option<&Path>) -> Result<(), Error> {
    let cve_list_base = records::cve_version(pool)
        .await?
        .map(|base| base.to_string());
    let (packages, vulnerability_ids) = match osv.mode {
        OsvMode::Full => (Vec::new(), Vec::new()),
        OsvMode::Ids | OsvMode::Fleet => {
            let (packages, dropped_packages) = if osv.mode == OsvMode::Fleet {
                fleet_packages(pool, &osv.exclude).await?
            } else {
                (Vec::new(), 0)
            };
            let aliases = records::fleet_aliases(pool).await?;
            let found = aliases.len();
            let ids: Vec<String> = aliases.into_iter().filter(|id| is_id(id)).collect();
            let dropped_ids = found - ids.len();
            if dropped_packages + dropped_ids > 0 {
                tracing::warn!(
                    dropped_packages,
                    dropped_ids,
                    "the scope leaves out packages and vulnerability IDs that break a scope rule"
                );
            }
            (packages, ids)
        }
    };
    let scope = Scope {
        format: SCOPE_FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        created_at: now().to_string(),
        osv_mode: osv.mode.name().to_owned(),
        cve_list_base,
        packages,
        vulnerability_ids,
    };
    let refuse = |reason: String| Error::Scope("written".to_owned(), reason);
    scope.check().map_err(refuse)?;
    let bytes = written(&scope).map_err(|error| refuse(error.to_string()))?;
    let at = |error: std::io::Error| {
        let path = out.map_or_else(|| "stdout".to_owned(), |out| out.display().to_string());
        Error::Entry(path, error.to_string())
    };
    match out {
        Some(out) => std::fs::write(out, bytes).map_err(at),
        None => std::io::stdout().write_all(&bytes).map_err(at),
    }
}

/// The OSV query of each package in scope not on the exclusion list, and how many break a scope rule.
async fn fleet_packages(
    pool: &PgPool,
    exclude: &Exclusion,
) -> Result<(Vec<PackageQuery>, usize), Error> {
    let kept = exclude.keep(records::fleet_purls(pool).await?);
    kept.log("the scope");
    let purls = kept.purls;
    let queries: BTreeSet<Query> = purls.iter().filter_map(|purl| osv::query(purl)).collect();
    let packages: Vec<PackageQuery> = queries.iter().filter_map(PackageQuery::of).collect();
    let dropped = queries.len() - packages.len();
    Ok((packages, dropped))
}

impl PackageQuery {
    /// The entry of `query` in a scope manifest; None when its fields break a scope rule.
    pub fn of(query: &Query) -> Option<Self> {
        let entry: Self = serde_json::from_value(query.json(None)).ok()?;
        (entry.query().ok().as_ref() == Some(query)).then_some(entry)
    }

    /// The OSV query: a purl with a version and without qualifiers or subpath, or an ecosystem,
    /// name and version.
    pub fn query(&self) -> Result<Query, String> {
        let package = &self.package;
        match (
            &package.purl,
            &package.name,
            &package.ecosystem,
            &self.version,
        ) {
            (Some(purl), None, None, None) => {
                let exact = !purl.contains(['?', '#'])
                    && osv::query(purl).as_ref() == Some(&Query::Purl(purl.clone()));
                if exact && plain(purl) {
                    Ok(Query::Purl(purl.clone()))
                } else {
                    Err(format!(
                        "the purl {purl:?} is not a purl with a version, without qualifiers or subpath"
                    ))
                }
            }
            (None, Some(name), Some(ecosystem), Some(version))
                if [name, ecosystem, version].iter().all(|part| plain(part)) =>
            {
                Ok(Query::Package {
                    ecosystem: ecosystem.clone(),
                    name: name.clone(),
                    version: version.clone(),
                })
            }
            _ => Err(format!(
                "the package {} is not a purl or an ecosystem, name and version",
                serde_json::to_string(self).unwrap_or_default()
            )),
        }
    }
}

impl Scope {
    /// The scope manifest of `bytes` when it keeps every rule; else the reason.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let scope: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("it is not a scope manifest: {error}"))?;
        scope.check()?;
        Ok(scope)
    }

    fn check(&self) -> Result<(), String> {
        if self.format != SCOPE_FORMAT {
            return Err(format!(
                "its format {:?} is not {SCOPE_FORMAT}",
                self.format
            ));
        }
        if self.format_version != FORMAT_VERSION {
            return Err(format!(
                "its format version {} is not {FORMAT_VERSION}",
                self.format_version
            ));
        }
        time(&self.created_at, "created_at")?;
        mode(&self.osv_mode)?;
        self.cve_list_base.as_deref().map(date).transpose()?;
        if self.packages.len() > MAX_PACKAGES || self.vulnerability_ids.len() > MAX_IDS {
            return Err(format!(
                "it lists more than {MAX_PACKAGES} packages or {MAX_IDS} vulnerability IDs"
            ));
        }
        if self.osv_mode == "full"
            && !(self.packages.is_empty() && self.vulnerability_ids.is_empty())
        {
            return Err("a full OSV mirror lists no packages or vulnerability IDs".to_owned());
        }
        if self.osv_mode == "ids" && !self.packages.is_empty() {
            return Err("an ids scope lists no packages".to_owned());
        }
        for package in &self.packages {
            package.query()?;
        }
        if let Some(bad) = self.vulnerability_ids.iter().find(|id| !is_id(id)) {
            return Err(format!("{bad:?} is not a vulnerability ID"));
        }
        Ok(())
    }

    /// The base as a date (checked already).
    pub fn base(&self) -> Option<Date> {
        self.cve_list_base
            .as_deref()
            .and_then(|base| date(base).ok())
    }
}

/// An OSV or alias ID that is safe as a URL segment and a zip member name: `[A-Za-z0-9._:+-]`,
/// starting with a letter or digit.
pub(super) fn is_id(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|first: char| first.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._:+-".contains(character))
}
