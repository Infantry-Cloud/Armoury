//! The six sources of a bundle as stubs, with what each publishes, and a fleet scope manifest.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use jiff::{Timestamp, Unit, civil::Date, tz::Offset};
use serde_json::{Value, json};

use super::{KeyPair, cosign};
use crate::blackbox::{
    TestResult,
    enrichment_stub::EnrichmentStub,
    feed_archives::sha256_hex,
    grype_listing::GrypeListing,
    records_stub::{RecordsStub, cve_record, osv_record},
    records_zip::delta,
    scan::{DB_BUILT, DB_SCHEMA},
};

pub const KEV_VERSION: &str = "2026.12.10";
pub const EPSS_DATE: &str = "2026-12-11";
/// The end-of-life document's `generated_at`, and its version (the same time in UTC).
pub const END_OF_LIFE_GENERATED: &str = "2026-12-12T00:07:21+00:00";
pub const END_OF_LIFE_VERSION: &str = "2026-12-12T00:07:21Z";
/// The OSV records of the scope, in ID order: by the Alpine query, the npm query (two pages) and by ID.
pub const SCOPE_RECORDS: [&str; 4] = [
    "ALPINE-CVE-2026-0007",
    "GHSA-aaaa-bbbb-cccc",
    "GHSA-pppp-qqqq-rrrr",
    "GO-2026-0001",
];
/// An OSV record that only a package outside the scope lists; it is the newest.
pub const OUTSIDE_RECORD: &str = "GHSA-xxxx-yyyy-zzzz";
/// The newest `modified` of `SCOPE_RECORDS`, as the online update writes a version.
pub const SCOPE_NEWEST: &str = "2026-12-10T08:00:00Z";
/// A scope vulnerability ID that OSV does not have (404).
pub const UNKNOWN_ID: &str = "CVE-2026-0404";
pub fn npm_query() -> Value {
    json!({ "package": { "purl": "pkg:npm/lib@1.0.0" } })
}

pub fn alpine_query() -> Value {
    json!({ "package": { "name": "musl", "ecosystem": "Alpine:v3.19" }, "version": "1.2.4-r2" })
}

/// A fleet scope manifest (architecture "Offline feed bundles", item 5) with `base` as the instance's
/// CVE List version: the npm and Alpine packages, one ID that OSV has, one that it does not, and one
/// that the npm package lists too (so a repeated fetch of it shows).
pub fn scope(base: Date) -> Value {
    let now = Timestamp::now();
    json!({
        "format": "armoury-bundle-scope",
        "format_version": 1,
        "created_at": now.round(Unit::Second).unwrap_or(now).to_string(),
        "osv_mode": "fleet",
        "cve_list_base": base.to_string(),
        "packages": [alpine_query(), npm_query()],
        "vulnerability_ids": [UNKNOWN_ID, "GO-2026-0001", SCOPE_RECORDS[1]],
    })
}

/// Writes `scope` as `name` in `folder`; gives the file and its `sha256:<hex>`.
pub fn scope_file(folder: &Path, name: &str, scope: &Value) -> TestResult<(PathBuf, String)> {
    let bytes = serde_json::to_vec_pretty(scope)?;
    let path = folder.join(name);
    std::fs::write(&path, &bytes)?;
    Ok((path, format!("sha256:{}", sha256_hex(&bytes))))
}

/// The six sources as stubs (the enrichment stub serves KEV, EPSS and end of life).
pub struct Sources {
    pub grype: GrypeListing,
    pub enrichment: EnrichmentStub,
    pub records: RecordsStub,
    /// The listed checksum of the Grype DB archive (`sha256:<hex>`).
    pub grype_checksum: String,
    /// Today (UTC), as the CVE List release tags name it.
    pub today: Date,
}

impl Sources {
    /// Every source published: a Grype DB, a KEV catalogue, EPSS scores, the CVE List deltas of the
    /// two days before today (the newer one empty), the OSV records of the constants above and the
    /// end-of-life data.
    pub fn published() -> TestResult<Self> {
        clear_of_day_change()?;
        let grype = GrypeListing::start()?;
        let sources = Self {
            grype_checksum: grype.publish(DB_SCHEMA, DB_BUILT),
            grype,
            enrichment: EnrichmentStub::start()?,
            records: RecordsStub::start()?,
            today: Offset::UTC.to_datetime(Timestamp::now()).date(),
        };
        sources.enrichment.publish_kev(
            KEV_VERSION,
            "2026-12-10T20:48:33Z",
            &[("CVE-2021-44228", "2021-12-10")],
        );
        sources
            .enrichment
            .publish_epss(EPSS_DATE, &[("CVE-2021-44228", "0.94358")]);
        sources.enrichment.publish_end_of_life(
            END_OF_LIFE_GENERATED,
            &[(
                "django",
                &["pkg:pypi/django"],
                &[
                    ("3.2", Some("2024-04-01"), true),
                    ("5.2", Some("2028-04-30"), false),
                ],
            )],
        );
        let changed = cve_record("CVE-2021-44228", "A record.", Some(9.8));
        sources
            .records
            .publish_delta(&sources.day(2)?.to_string(), delta(&[changed])?);
        sources
            .records
            .publish_delta(&sources.day(1)?.to_string(), delta(&[])?);
        let [alpine, npm, paged, by_id] = SCOPE_RECORDS;
        let records = &sources.records;
        records.publish_osv(
            osv_record(alpine, "2026-12-09T08:00:00Z", &[], "Musl."),
            &[alpine_query()],
        );
        records.publish_osv(
            osv_record(npm, SCOPE_NEWEST, &["CVE-2026-0042"], "First."),
            &[npm_query()],
        );
        records.publish_osv_on_second_page(
            osv_record(paged, "2026-12-07T08:00:00Z", &[], "Paged."),
            &npm_query(),
        );
        records.publish_osv(osv_record(by_id, "2026-12-08T08:00:00Z", &[], "Go."), &[]);
        records.publish_osv(
            osv_record(OUTSIDE_RECORD, "2026-12-11T09:00:00Z", &[], "Outside."),
            &[json!({ "package": { "purl": "pkg:npm/other@2.0.0" } })],
        );
        Ok(sources)
    }

    /// The day `ago` days before today.
    pub fn day(&self, ago: i64) -> TestResult<Date> {
        Ok(self.today.checked_sub(jiff::Span::new().days(ago))?)
    }

    /// The whole environment of `armoury bundle create`: the stub URLs, the cosign path and the
    /// password of `keys`. No database or object store setting: `create` needs neither.
    pub fn env(&self, keys: &KeyPair) -> TestResult<Vec<(String, String)>> {
        let mut env = vec![
            ("ARMOURY_TEST_GRYPE_DB_LISTING".to_owned(), self.grype.url()),
            (
                "ARMOURY_TEST_COSIGN".to_owned(),
                cosign()?.display().to_string(),
            ),
            ("COSIGN_PASSWORD".to_owned(), keys.password.clone()),
        ];
        let stubs = self.enrichment.env().into_iter().chain(self.records.env());
        for (name, value) in stubs {
            env.push((name.to_owned(), value.unwrap_or_default()));
        }
        Ok(env)
    }

    /// Every request to a source so far.
    pub fn requests(&self) -> Vec<String> {
        let mut requests = self.grype.requests();
        requests.extend(self.enrichment.requests());
        requests.extend(self.records.requests());
        requests
    }
}

/// Within this long of a UTC midnight, a test waits for the new day.
const DAY_CHANGE_MARGIN: Duration = Duration::from_secs(300);

/// NOTE: the stubs and `armoury` each read the UTC date, so a test does not start close to midnight.
fn clear_of_day_change() -> TestResult {
    let deadline = Instant::now() + DAY_CHANGE_MARGIN + Duration::from_secs(60);
    loop {
        let now = Timestamp::now();
        let tomorrow = Offset::UTC.to_datetime(now).date().tomorrow()?;
        let midnight = Offset::UTC.to_timestamp(tomorrow.at(0, 0, 0, 0))?;
        let left = Duration::try_from(midnight.duration_since(now))?;
        if left >= DAY_CHANGE_MARGIN {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(
                format!("the UTC date did not change in time: {left:?} to midnight").into(),
            );
        }
        eprintln!("a UTC midnight is {left:?} away: waiting for the new day");
        std::thread::sleep((left + Duration::from_secs(1)).min(Duration::from_secs(10)));
    }
}
