//! Story 4.5 `armoury bundle create` plans (no database; stubs of the six sources, the pinned
//! cosign): the CVE List catch-up branches, a scope without a base, a full-mode scope, a fleet
//! scope that matches no OSV record (architecture item 4) and an `ids` scope (Story 4.12).

use jiff::Timestamp;
use serde_json::{Value, json};

use crate::blackbox::{
    TestResult,
    bundle::{
        Operator, Run,
        archive::{assert_layout, component, entries, manifest, only_file, zip_members},
        sources::{UNKNOWN_ID, scope, scope_file},
    },
    records_stub::{BASELINE_MINIMUM, cve_record},
    records_zip::baseline,
};

/// A component's `published` as a time.
fn published(component: &Value) -> TestResult<Timestamp> {
    Ok(component["published"]
        .as_str()
        .unwrap_or_default()
        .parse()?)
}

/// The midnight (UTC) that starts `day`.
fn midnight(day: &str) -> TestResult<Timestamp> {
    Ok(format!("{day}T00:00:00Z").parse()?)
}

/// Publishes a valid CVE List baseline of `day`.
fn publish_baseline(operator: &Operator, day: &str) -> TestResult {
    let record = cve_record("CVE-2021-44228", "A record.", Some(10.0));
    let published = baseline(&[record], BASELINE_MINIMUM)?;
    operator.sources.records.publish_baseline(day, published);
    Ok(())
}

/// Runs `create` with `scope` (none: a complete bundle); gives the manifest after the layout check.
fn created(operator: &Operator, scope: Option<&Value>, files: usize) -> TestResult<Value> {
    let scope = scope
        .map(|scope| scope_file(&operator.work.path, "scope.json", scope))
        .transpose()?;
    let (bundle, run): (_, Run) = operator.create(
        scope.as_ref().map(|(path, _)| path.as_path()),
        &operator.env()?,
    )?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let entries = entries(&std::fs::read(bundle)?)?;
    let manifest = manifest(&entries)?;
    assert_layout(&entries, &manifest, files);
    Ok(manifest)
}

#[test]
fn a_base_over_thirty_days_old_gets_a_baseline() -> TestResult {
    let operator = Operator::ready("oldbase")?;
    let today = operator.sources.today.to_string();
    publish_baseline(&operator, &today)?;
    let old = operator.sources.day(45)?;
    // The Grype DB, KEV, EPSS, the CVE List baseline, the fleet OSV zip and the end-of-life document.
    let manifest = created(&operator, Some(&scope(old)), 6)?;
    assert_eq!(manifest["scope"]["cve_list_base"], old.to_string());
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "baseline");
    assert!(cve_list.get("base").is_none(), "{cve_list}");
    assert_eq!(cve_list["version"], today);
    assert_eq!(component(&manifest, "osv")?["mode"], "fleet");
    Ok(())
}

#[test]
fn a_scope_without_a_base_gets_a_baseline() -> TestResult {
    let operator = Operator::ready("nobase")?;
    let today = operator.sources.today.to_string();
    publish_baseline(&operator, &today)?;
    // An instance with no CVE List yet exports no base (`sources::scope` always has one).
    let mut fresh = scope(operator.sources.today);
    fresh["cve_list_base"] = Value::Null;
    // The Grype DB, KEV, EPSS, the CVE List baseline, the fleet OSV zip and the end-of-life document.
    let manifest = created(&operator, Some(&fresh), 6)?;
    assert_eq!(manifest["scope"]["cve_list_base"], Value::Null);
    assert_eq!(manifest["scope"]["osv_mode"], "fleet");
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "baseline");
    assert!(cve_list.get("base").is_none(), "{cve_list}");
    assert_eq!(cve_list["version"], today);
    let osv = component(&manifest, "osv")?;
    assert_eq!(osv["mode"], "fleet");
    assert_eq!(osv["files"][0]["path"], "components/osv/fleet.zip");
    let other: Vec<String> = operator
        .sources
        .records
        .requests()
        .into_iter()
        .filter(|request| request.contains("_delta_") || request.contains("all.zip"))
        .collect();
    assert!(other.is_empty(), "no delta and no mirror: {other:?}");
    Ok(())
}

#[test]
fn a_missing_delta_of_yesterday_ends_the_plan() -> TestResult {
    let operator = Operator::ready("noyesterday")?;
    let yesterday = operator.sources.day(1)?.to_string();
    operator.sources.records.withdraw_delta(&yesterday);
    let base = operator.sources.day(2)?;
    // The Grype DB, KEV, EPSS, the delta of the base day, the OSV zip and the end-of-life document.
    let manifest = created(&operator, Some(&scope(base)), 6)?;
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "delta");
    assert_eq!(cve_list["base"], base.to_string());
    assert_eq!(cve_list["version"], yesterday);
    assert_eq!(published(cve_list)?, midnight(&yesterday)?);
    assert_eq!(cve_list["files"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[test]
fn without_todays_baseline_yesterdays_is_carried() -> TestResult {
    let operator = Operator::ready("oldbaseline")?;
    let yesterday = operator.sources.day(1)?.to_string();
    publish_baseline(&operator, &yesterday)?;
    // The Grype DB, KEV, EPSS, the CVE List baseline, `all.zip` and the end-of-life document.
    let manifest = created(&operator, None, 6)?;
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "baseline");
    assert_eq!(cve_list["version"], yesterday);
    assert_eq!(published(cve_list)?, midnight(&yesterday)?);
    let source = operator.sources.records.baseline_url(&yesterday);
    assert_eq!(cve_list["source"], source);
    Ok(())
}

#[test]
fn a_baseline_in_a_later_release_of_its_day_is_found() -> TestResult {
    let operator = Operator::ready("laterrelease")?;
    let (today, yesterday) = (
        operator.sources.today.to_string(),
        operator.sources.day(1)?.to_string(),
    );
    // DW-178: `cve_<today>_0000Z` holds the day before's baseline, and `_0100Z` holds today's.
    let record = || cve_record("CVE-2021-44228", "A record.", Some(10.0));
    let records = &operator.sources.records;
    let midnight_tag = format!("cve_{today}_0000Z");
    records.publish_baseline_in(
        &midnight_tag,
        &yesterday,
        baseline(&[record()], BASELINE_MINIMUM)?,
    );
    let later = format!("cve_{today}_0100Z");
    records.publish_baseline_in(&later, &today, baseline(&[record()], BASELINE_MINIMUM)?);
    // The Grype DB, KEV, EPSS, the CVE List baseline, `all.zip` and the end-of-life document.
    let manifest = created(&operator, None, 6)?;
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "baseline");
    assert_eq!(cve_list["version"], today);
    assert_eq!(cve_list["source"], records.baseline_url_in(&later, &today));
    Ok(())
}

#[test]
fn a_full_mode_scope_carries_the_mirror_and_the_deltas() -> TestResult {
    let operator = Operator::ready("fullscope")?;
    let base = operator.sources.day(2)?;
    let mut full = scope(base);
    full["osv_mode"] = json!("full");
    full["packages"] = json!([]);
    full["vulnerability_ids"] = json!([]);
    // The Grype DB, KEV, EPSS, two CVE List deltas, `all.zip` and the end-of-life document.
    let manifest = created(&operator, Some(&full), 7)?;
    assert_eq!(manifest["scope"]["osv_mode"], "full");
    let osv = component(&manifest, "osv")?;
    assert_eq!(osv["mode"], "full");
    assert_eq!(osv["files"][0]["path"], "components/osv/all.zip");
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "delta");
    assert_eq!(cve_list["base"], base.to_string());
    let api: Vec<String> = operator
        .sources
        .records
        .requests()
        .into_iter()
        .filter(|request| request.contains("/v1/"))
        .collect();
    assert!(api.is_empty(), "no OSV API request: {api:?}");
    Ok(())
}

#[test]
fn a_fleet_scope_without_a_record_carries_an_empty_zip() -> TestResult {
    let operator = Operator::ready("norecord")?;
    let mut unknown = scope(operator.sources.day(2)?);
    unknown["packages"] = json!([]);
    unknown["vulnerability_ids"] = json!([UNKNOWN_ID]);
    // The Grype DB, KEV, EPSS, two CVE List deltas, the OSV zip and the end-of-life document.
    let manifest = created(&operator, Some(&unknown), 7)?;
    let osv = component(&manifest, "osv")?;
    assert_eq!(osv["mode"], "fleet");
    // No record matched, so the version is the bundle's own time.
    assert_eq!(osv["version"], manifest["created_at"], "{osv}");
    assert_eq!(osv["published"], manifest["created_at"], "{osv}");
    let bundle = operator.out.join("fleet.tar");
    let run = operator.verify(&operator.keys.public, &bundle)?;
    assert_eq!(run.code, Some(0), "an empty zip verifies: {}", run.stderr);
    let entries = entries(&std::fs::read(&bundle)?)?;
    let members = zip_members(only_file(&entries, &manifest, "osv")?)?;
    assert!(members.is_empty(), "{} members", members.len());
    let records = &operator.sources.records;
    assert!(
        records.queries().is_empty(),
        "no querybatch: {:?}",
        records.queries()
    );
    let asked = format!("GET /osv/v1/vulns/{UNKNOWN_ID}");
    assert!(
        records.requests().contains(&asked),
        "{:?}",
        records.requests()
    );
    Ok(())
}

#[test]
fn an_ids_scope_carries_the_records_of_its_ids() -> TestResult {
    let operator = Operator::ready("idsscope")?;
    let mut ids = scope(operator.sources.day(2)?);
    ids["osv_mode"] = json!("ids");
    ids["packages"] = json!([]);
    // The Grype DB, KEV, EPSS, two CVE List deltas, the OSV zip and the end-of-life document.
    let manifest = created(&operator, Some(&ids), 7)?;
    assert_eq!(manifest["scope"]["osv_mode"], "ids");
    let osv = component(&manifest, "osv")?;
    assert_eq!(osv["mode"], "ids");
    assert_eq!(osv["files"][0]["path"], "components/osv/ids.zip");
    let bundle = operator.out.join("fleet.tar");
    let run = operator.verify(&operator.keys.public, &bundle)?;
    assert_eq!(run.code, Some(0), "an ids bundle verifies: {}", run.stderr);
    let entries = entries(&std::fs::read(&bundle)?)?;
    let members = zip_members(only_file(&entries, &manifest, "osv")?)?;
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["GHSA-aaaa-bbbb-cccc.json", "GO-2026-0001.json"]);
    // Story 4.12: each scope ID by a GET, and no request holds a package.
    let records = &operator.sources.records;
    assert!(records.queries().is_empty(), "{:?}", records.queries());
    let osv_requests: Vec<String> = records
        .request_texts()
        .into_iter()
        .filter(|text| text.contains(" /osv/"))
        .collect();
    let mut asked: Vec<&str> = osv_requests.iter().map(String::as_str).collect();
    asked.sort_unstable();
    let expected = [UNKNOWN_ID, "GHSA-aaaa-bbbb-cccc", "GO-2026-0001"]
        .map(|id| format!("GET /osv/v1/vulns/{id} "));
    let mut expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    expected.sort_unstable();
    assert_eq!(asked, expected);
    Ok(())
}
