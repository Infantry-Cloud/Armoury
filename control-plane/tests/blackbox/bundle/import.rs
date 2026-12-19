//! Story 4.6 helpers: the bundles of an import (a first one on a CVE List baseline, a newer one), their
//! broken forms, an air-gapped control plane that trusts the operator key, the import call and its checks.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, Unit, civil::Date};
use serde_json::{Value, json};

use super::{
    KeyPair, Operator,
    archive::{BLOCK, SIGNATURE, entries, manifest, raw},
    bundle,
    sources::{SCOPE_RECORDS, scope, scope_file},
};
use crate::blackbox::{
    Response, Server, TestResult,
    auth::COOKIE,
    database::Store,
    feed_archives::sha256_hex,
    records_stub::{BASELINE_MINIMUM, cve_record, osv_record},
    records_zip::baseline,
    scan::{DB_SCHEMA, FakeGrype},
};

pub const IMPORTS: &str = "/api/v1/feed-bundles";
/// The trusted public keys of the chart value `CHART_VALUE`, as PEM blocks.
pub const TRUSTED_KEYS: &str = "ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS";
pub const CHART_VALUE: &str = "control-plane.feeds.bundle.trustedPublicKeys";
pub const NOT_NEWER: &str = "This bundle is not newer than the active feeds";
pub const UNTRUSTED: &str = "signed by a key that this instance does not trust";
/// The import cap (8 GiB).
pub const CAP: u64 = 8 << 30;
/// How long an import's answer may take: it activates a 100,000-record CVE List baseline in the
/// request, through the test database's port-forward.
const IMPORT_WAIT: Duration = Duration::from_secs(600);
/// The freshness entries that a failed import marks stale: the five feeds and the bundle.
pub const MARKED: [&str; 6] = [
    "vulnerability_db",
    "kev",
    "epss",
    "cve_list",
    "osv",
    "bundle",
];
/// The newer bundle's end-of-life `generated_at`, a day after the first's.
pub const NEWER_END_OF_LIFE: &str = "2026-12-13T00:07:21+00:00";
/// An issue of the scan fixture that only the newer bundle's KEV lists.
pub const NEWLY_EXPLOITED: &str = "CVE-2023-44487";

/// A DB `built` time `hours` before now, to the second, as the Grype listing writes it.
fn built(hours: i64) -> TestResult<String> {
    let at = Timestamp::now() - SignedDuration::from_hours(hours);
    Ok(at.round(Unit::Second)?.to_string())
}

/// An operator's sources with a first DB two days old and yesterday's CVE List baseline.
pub struct Imports {
    pub operator: Operator,
    /// The DB version of the first and of the newer bundle (`<schema>_<built>`).
    pub first_db: String,
    pub newer_db: String,
    newer_built: String,
}

impl Imports {
    pub fn ready(label: &str) -> TestResult<Self> {
        let operator = Operator::ready(label)?;
        let (first_built, newer_built) = (built(48)?, built(24)?);
        operator.sources.grype.publish(DB_SCHEMA, &first_built);
        let record = cve_record("CVE-2021-44228", "A record.", Some(10.0));
        let yesterday = operator.sources.day(1)?.to_string();
        let published = baseline(&[record], BASELINE_MINIMUM)?;
        operator
            .sources
            .records
            .publish_baseline(&yesterday, published);
        Ok(Self {
            operator,
            first_db: format!("{DB_SCHEMA}_{first_built}"),
            newer_db: format!("{DB_SCHEMA}_{newer_built}"),
            newer_built,
        })
    }

    /// The first bundle: its scope has no CVE List base, so it carries yesterday's baseline.
    pub fn first(&self) -> TestResult<PathBuf> {
        self.create("first", &self.baseline_scope(), &self.operator.keys)
    }

    /// Publishes only the newer DB: its bundle carries the first bundle's other components.
    pub fn newer_db_only(&self) -> TestResult<PathBuf> {
        let sources = &self.operator.sources;
        sources.grype.publish(DB_SCHEMA, &self.newer_built);
        self.create("newerdb", &self.baseline_scope(), &self.operator.keys)
    }

    fn baseline_scope(&self) -> Value {
        let mut scope = scope(self.operator.sources.today);
        scope["cve_list_base"] = Value::Null;
        scope
    }

    /// Publishes a newer DB, KEV (with `NEWLY_EXPLOITED`), EPSS, OSV record and end-of-life document;
    /// their bundle on yesterday.
    pub fn newer(&self) -> TestResult<PathBuf> {
        let sources = &self.operator.sources;
        sources.grype.publish(DB_SCHEMA, &self.newer_built);
        sources.enrichment.publish_kev(
            "2026.12.11",
            "2026-12-11T20:48:33Z",
            &[
                ("CVE-2021-44228", "2021-12-10"),
                (NEWLY_EXPLOITED, "2026-12-11"),
            ],
        );
        sources.enrichment.publish_epss(
            "2026-12-12",
            &[("CVE-2021-44228", "0.95"), (NEWLY_EXPLOITED, "0.9")],
        );
        let corrected = osv_record(SCOPE_RECORDS[3], "2026-12-12T08:00:00Z", &[], "Go, again.");
        sources.records.publish_osv(corrected, &[]);
        sources.enrichment.publish_end_of_life(
            NEWER_END_OF_LIFE,
            &[(
                "django",
                &["pkg:pypi/django"],
                &[
                    ("3.2", Some("2024-04-01"), true),
                    ("5.2", Some("2028-04-30"), false),
                ],
            )],
        );
        self.on_base("newer", sources.day(1)?, &self.operator.keys)
    }

    /// A bundle `name` of what the sources publish now, on the CVE List `base`, signed with `keys`.
    pub fn on_base(&self, name: &str, base: Date, keys: &KeyPair) -> TestResult<PathBuf> {
        self.create(name, &scope(base), keys)
    }

    fn create(&self, name: &str, scope: &Value, keys: &KeyPair) -> TestResult<PathBuf> {
        let work = &self.operator.work.path;
        let (scope, _) = scope_file(work, &format!("{name}-scope.json"), scope)?;
        let out = self.operator.out.join(format!("{name}.tar"));
        let (key, scope, path) = (
            keys.private.display().to_string(),
            scope.display().to_string(),
            out.display().to_string(),
        );
        let args = ["create", "--key", &key, "--scope", &scope, "--out", &path];
        let run = bundle(work, &args, &self.operator.sources.env(keys)?)?;
        if run.code != Some(0) {
            return Err(format!("bundle create {name}: {:?}\n{}", run.code, run.stderr).into());
        }
        Ok(out)
    }

    /// The setting that trusts the operator's public key.
    pub fn trust(&self) -> TestResult<(&'static str, Option<String>)> {
        let public = std::fs::read_to_string(&self.operator.keys.public)?;
        Ok((TRUSTED_KEYS, Some(public)))
    }
}

/// Makes `store` serve air-gapped with `grype` and the operator's public key as the one trusted key.
pub fn trusting(store: &mut Store, grype: &FakeGrype, imports: &Imports) -> TestResult {
    store.settings.air_gapped = true;
    store.settings.serve_env.extend(grype.env());
    store.settings.serve_env.push(imports.trust()?);
    Ok(())
}

/// The headers of an import by `session`.
fn headers(cookie: &str) -> [(&str, &str); 2] {
    [
        ("Cookie", cookie),
        ("Content-Type", "application/octet-stream"),
    ]
}

/// `POST /api/v1/feed-bundles` of the file `bundle` by `session`.
pub fn import(server: &Server, session: &str, bundle: &Path) -> TestResult<Response> {
    import_bytes(server, session, &std::fs::read(bundle)?)
}

/// `POST /api/v1/feed-bundles` of `tar` by `session`.
pub fn import_bytes(server: &Server, session: &str, tar: &[u8]) -> TestResult<Response> {
    let cookie = format!("{COOKIE}={session}");
    server.send_on_continue_within("POST", IMPORTS, &headers(&cookie), tar, IMPORT_WAIT)
}

/// An import by `session` whose head says `length` bytes, of which none is sent yet.
pub fn import_head(server: &Server, session: &str, length: u64) -> TestResult<std::net::TcpStream> {
    let cookie = format!("{COOKIE}={session}");
    let stream = server.open("POST", IMPORTS, &headers(&cookie), length)?;
    stream.set_read_timeout(Some(IMPORT_WAIT))?;
    Ok(stream)
}

/// The `manifest.json` bytes of `bundle`.
fn manifest_bytes(bundle: &Path) -> TestResult<Vec<u8>> {
    let tar = std::fs::read(bundle)?;
    entries(&tar)?
        .into_iter()
        .find(|entry| entry.path == "manifest.json")
        .map(|entry| entry.bytes)
        .ok_or_else(|| "the bundle has no manifest.json".into())
}

/// `sha256:<hex>` of the bundle's `manifest.json`.
pub fn manifest_digest(bundle: &Path) -> TestResult<String> {
    Ok(format!("sha256:{}", sha256_hex(&manifest_bytes(bundle)?)))
}

/// The manifest of `bundle`.
pub fn manifest_of(bundle: &Path) -> TestResult<Value> {
    manifest(&entries(&std::fs::read(bundle)?)?)
}

pub fn time(value: &Value) -> TestResult<Timestamp> {
    Ok(value.as_str().ok_or("not a time")?.parse()?)
}

/// Asserts a 201 import of `bundle`: its manifest digest and time, and each component of the manifest
/// in its order with its version and the outcome in `outcomes`; gives the answer.
pub fn assert_imported(
    response: &Response,
    bundle: &Path,
    outcomes: [&str; 6],
) -> TestResult<Value> {
    assert_eq!(response.status, 201, "{}", response.body);
    let answer = response.json()?;
    let manifest = manifest_of(bundle)?;
    assert_eq!(answer["manifest_digest"], manifest_digest(bundle)?);
    assert_eq!(time(&answer["created_at"])?, time(&manifest["created_at"])?);
    let expected: Vec<Value> = manifest["components"]
        .as_array()
        .ok_or("the manifest has no components")?
        .iter()
        .zip(outcomes)
        .map(|(component, outcome)| {
            json!({ "name": component["name"], "version": component["version"], "outcome": outcome })
        })
        .collect();
    assert_eq!(answer["components"], json!(expected), "{answer}");
    Ok(answer)
}

/// The broken forms of `bundle`, each with the import's reason: a changed byte in its KEV file (only
/// the import's own checksum check sees it), the tar cut inside its largest file, and no signature.
pub fn broken(bundle: &Path) -> TestResult<Vec<(&'static str, Vec<u8>, String)>> {
    let tar = std::fs::read(bundle)?;
    let entries = entries(&tar)?;
    let kev = entries
        .iter()
        .find(|entry| entry.path.starts_with("components/kev/"))
        .ok_or("a bundle without a KEV file")?;
    let mut changed = tar.clone();
    changed[kev.data_at] ^= 1;
    let largest = entries
        .iter()
        .skip(2)
        .max_by_key(|entry| entry.bytes.len())
        .ok_or("a bundle without a component")?;
    let cut = tar[..largest.data_at + largest.bytes.len() / 2].to_vec();
    let mut unsigned: Vec<u8> = entries
        .iter()
        .filter(|entry| entry.path != SIGNATURE)
        .flat_map(|entry| raw(&tar, entry).to_vec())
        .collect();
    unsigned.resize(unsigned.len() + 2 * BLOCK, 0);
    let changed_reason = format!("{}: its size or SHA-256 is not the manifest's", kev.path);
    Ok(vec![
        ("a changed byte", changed, changed_reason),
        (
            "a cut tar",
            cut,
            format!("{}: it is cut short", largest.path),
        ),
        (
            "no signature",
            unsigned,
            format!("{SIGNATURE}: it is missing"),
        ),
    ])
}

/// `bundle` with one byte of its signed `manifest.json` changed; the tar itself stays well formed.
pub fn changed_manifest(bundle: &Path) -> TestResult<Vec<u8>> {
    let mut tar = std::fs::read(bundle)?;
    let manifest = entries(&tar)?
        .into_iter()
        .find(|entry| entry.path == "manifest.json")
        .ok_or("the bundle has no manifest.json")?;
    tar[manifest.data_at] ^= 1;
    Ok(tar)
}

/// An import by `session` with the body type `content_type`, or with none.
pub fn import_typed(
    server: &Server,
    session: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> TestResult<Response> {
    let cookie = format!("{COOKIE}={session}");
    let mut headers = vec![("Cookie", cookie.as_str())];
    headers.extend(content_type.map(|kind| ("Content-Type", kind)));
    server.send_on_continue_within("POST", IMPORTS, &headers, body, IMPORT_WAIT)
}
