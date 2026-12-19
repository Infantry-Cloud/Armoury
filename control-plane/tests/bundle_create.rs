//! Story 4.5 `armoury bundle create` tests (no database; stubs of the six sources, the pinned cosign):
//! a fleet bundle and a complete bundle hold every feed with its manifest (architecture "Offline feed
//! bundles", items 2 to 5), and fleet OSV asks only for the scope.

use std::io::Read;

use jiff::{Timestamp, tz::Offset};
use serde_json::{Value, json};

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, Operator,
        archive::{
            assert_layout, component, entries, listed_files, manifest, only_file, zip_members,
        },
        bundle, listed,
        sources::{
            END_OF_LIFE_VERSION, EPSS_DATE, KEV_VERSION, OUTSIDE_RECORD, SCOPE_NEWEST,
            SCOPE_RECORDS, UNKNOWN_ID, alpine_query, npm_query, scope, scope_file,
        },
    },
    feed_archives::sha256_hex,
    records_stub::{BASELINE_MINIMUM, cve_record, osv_as_served, osv_record},
    records_zip::baseline,
    scan::{DB_BUILT, DB_SCHEMA, DB_VERSION},
};

/// A component's `published` as a time.
fn published(component: &Value) -> TestResult<Timestamp> {
    let text = component["published"].as_str().unwrap_or_default();
    Ok(text.parse()?)
}

/// Every string in `value`, at any depth.
fn leaves(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| leaves(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| leaves(field, into)),
        _ => {}
    }
}

/// The midnight (UTC) that starts `day`.
fn midnight(day: &str) -> TestResult<Timestamp> {
    Ok(format!("{day}T00:00:00Z").parse()?)
}

fn gunzipped(bytes: &[u8]) -> TestResult<String> {
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes).read_to_string(&mut text)?;
    Ok(text)
}

#[test]
fn a_fleet_bundle_holds_every_feed_with_its_manifest() -> TestResult {
    let fleet = Fleet::create("fleet")?;
    let sources = &fleet.operator.sources;
    assert_eq!(listed(&fleet.operator.out)?, ["fleet.tar"]);
    let entries = entries(&std::fs::read(&fleet.bundle)?)?;
    let manifest = manifest(&entries)?;
    // The Grype DB, KEV, EPSS, two CVE List deltas, the OSV zip and the end-of-life document.
    assert_layout(&entries, &manifest, 7);
    let base = sources.day(2)?.to_string();
    let yesterday = sources.day(1)?.to_string();
    let delta = |day: &str| format!("components/cve_list/{day}_delta_CVEs_at_end_of_day.zip");
    let paths: Vec<String> = listed_files(&manifest)
        .into_iter()
        .map(|(path, ..)| path)
        .collect();
    assert_eq!(
        paths,
        [
            "components/grype_db/db.tar.zst".to_owned(),
            "components/kev/known_exploited_vulnerabilities.json".to_owned(),
            "components/epss/epss_scores.csv.gz".to_owned(),
            delta(&base),
            delta(&yesterday),
            "components/osv/fleet.zip".to_owned(),
            "components/end_of_life/products-full.json".to_owned(),
        ]
    );
    assert_eq!(
        manifest["scope"],
        json!({ "checksum": fleet.scope_checksum, "osv_mode": "fleet", "cve_list_base": base })
    );

    // Each component has the source, the version and the bytes of its online update.
    let grype = component(&manifest, "grype_db")?;
    assert_eq!(
        grype["source"],
        sources.grype.archive_url(DB_SCHEMA, DB_BUILT)
    );
    assert_eq!(grype["version"], DB_VERSION);
    assert_eq!(published(grype)?, DB_BUILT.parse::<Timestamp>()?);
    assert_eq!(grype["files"][0]["checksum"], sources.grype_checksum);
    let kev = component(&manifest, "kev")?;
    let [(_, kev_url), (_, epss_url), (_, end_of_life_url)] = sources.enrichment.env();
    assert_eq!(kev["source"], kev_url.unwrap_or_default());
    assert_eq!(kev["version"], KEV_VERSION);
    assert_eq!(
        published(kev)?,
        "2026-12-10T20:48:33Z".parse::<Timestamp>()?
    );
    // Each document as the source served it, byte for byte.
    let catalogue = only_file(&entries, &manifest, "kev")?;
    assert!(catalogue == sources.enrichment.kev_bytes(), "the KEV bytes");
    let carried = catalogue;
    let catalogue: Value = serde_json::from_slice(catalogue)?;
    let mut rewritten = serde_json::to_vec_pretty(&catalogue)?;
    rewritten.push(b'\n');
    assert!(
        carried != rewritten,
        "the KEV bytes are not a re-written copy"
    );
    assert_eq!(catalogue["catalogVersion"], KEV_VERSION);
    let epss = component(&manifest, "epss")?;
    // The current URL redirects to the dated file: that one is the source.
    assert_ne!(epss["source"], epss_url.unwrap_or_default());
    assert_eq!(epss["source"], sources.enrichment.epss_url(EPSS_DATE));
    assert_eq!(epss["version"], EPSS_DATE);
    // The `score_date` of the file's comment line.
    let scored: Timestamp = format!("{EPSS_DATE}T12:00:20Z").parse()?;
    assert_eq!(published(epss)?, scored);
    let scores = only_file(&entries, &manifest, "epss")?;
    assert!(scores == sources.enrichment.epss_bytes()?, "the EPSS bytes");
    let scores = gunzipped(scores)?;
    assert!(scores.contains("CVE-2021-44228,0.94358"), "{scores}");
    // End of life: the products document as served, versioned by its `generated_at` (Story 4.9).
    let end_of_life = component(&manifest, "end_of_life")?;
    assert_eq!(end_of_life["source"], end_of_life_url.unwrap_or_default());
    assert_eq!(end_of_life["version"], END_OF_LIFE_VERSION);
    assert_eq!(
        published(end_of_life)?,
        END_OF_LIFE_VERSION.parse::<Timestamp>()?
    );
    let document = only_file(&entries, &manifest, "end_of_life")?;
    assert!(
        document == sources.enrichment.end_of_life_bytes(),
        "the end-of-life bytes"
    );

    // The CVE List: the deltas from the scope's base to today, in order; the newer one is empty.
    let cve_list = component(&manifest, "cve_list")?;
    let [(_, releases), (_, osv_api), _] = sources.records.env();
    assert_eq!(cve_list["kind"], "delta");
    assert_eq!(cve_list["base"], base);
    assert_eq!(cve_list["version"], sources.today.to_string());
    assert_eq!(published(cve_list)?, midnight(&sources.today.to_string())?);
    // The release download URL that each delta's URL starts with.
    assert_eq!(cve_list["source"], releases.unwrap_or_default());
    let deltas: Vec<Vec<String>> = entries
        .iter()
        .filter(|entry| entry.path.starts_with("components/cve_list/"))
        .map(|entry| {
            Ok(zip_members(&entry.bytes)?
                .into_iter()
                .map(|(name, _)| name)
                .collect())
        })
        .collect::<TestResult<_>>()?;
    assert_eq!(
        deltas,
        [vec!["deltaCves/CVE-2021-44228.json".to_owned()], vec![]]
    );
    for day in [&base, &yesterday] {
        let carried = entries
            .iter()
            .find(|entry| entry.path == delta(day))
            .ok_or("a delta")?;
        let published = sources.records.delta_bytes(day);
        assert!(carried.bytes == published, "the delta bytes of {day}");
    }

    // OSV: a zip of `<id>.json` in ID order, each the record as OSV served it.
    let osv = component(&manifest, "osv")?;
    assert_eq!(osv["mode"], "fleet");
    assert_eq!(osv["version"], SCOPE_NEWEST);
    assert_eq!(published(osv)?, SCOPE_NEWEST.parse::<Timestamp>()?);
    // The OSV API that the querybatch and record URLs start with.
    assert_eq!(osv["source"], osv_api.unwrap_or_default());
    let members = zip_members(only_file(&entries, &manifest, "osv")?)?;
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, SCOPE_RECORDS.map(|id| format!("{id}.json")));
    let record = osv_record(SCOPE_RECORDS[1], SCOPE_NEWEST, &["CVE-2026-0042"], "First.");
    assert_eq!(
        String::from_utf8_lossy(&members[1].1),
        osv_as_served(&record)
    );
    assert_ne!(
        members[1].1,
        record.to_string().into_bytes(),
        "not a re-written record"
    );

    // No scope content in the logs: no text of the scope's IDs or packages.
    let fixture = scope(sources.day(2)?);
    let mut parts = Vec::new();
    leaves(&fixture["vulnerability_ids"], &mut parts);
    leaves(&fixture["packages"], &mut parts);
    assert_eq!(
        parts.len(),
        7,
        "three IDs, a purl and three Alpine parts: {parts:?}"
    );
    for part in parts {
        assert!(!part.is_empty(), "an empty scope text");
        assert!(!fleet.run.stderr.contains(&part), "{part} is logged");
    }
    Ok(())
}

#[test]
fn fleet_osv_asks_only_for_the_scope() -> TestResult {
    let fleet = Fleet::create("fleetosv")?;
    let records = &fleet.operator.sources.records;

    // The scope's two packages and the second page of one; no other query.
    let mut paged = npm_query();
    paged["page_token"] = json!("page-2");
    let mut queries: Vec<String> = records.queries().iter().map(Value::to_string).collect();
    queries.sort();
    let mut expected = [alpine_query(), npm_query(), paged].map(|query| query.to_string());
    expected.sort();
    assert_eq!(queries, expected);

    // One GET for each ID, also for the one that a package lists and the scope names (one of them a
    // 404); no mirror, no baseline.
    let requests = records.requests();
    let mut asked: Vec<&str> = requests
        .iter()
        .filter_map(|request| request.strip_prefix("GET /osv/v1/vulns/"))
        .collect();
    asked.sort_unstable();
    let mut wanted = [SCOPE_RECORDS.as_slice(), &[UNKNOWN_ID]].concat();
    wanted.sort_unstable();
    assert_eq!(asked, wanted);
    let other: Vec<&String> = requests
        .iter()
        .filter(|request| request.contains("all.zip") || request.contains("at_midnight"))
        .collect();
    assert!(other.is_empty(), "{other:?}");

    // A record that only a package outside the scope lists is not in the bundle.
    let entries = entries(&std::fs::read(&fleet.bundle)?)?;
    let manifest = manifest(&entries)?;
    let members = zip_members(only_file(&entries, &manifest, "osv")?)?;
    assert_eq!(members.len(), SCOPE_RECORDS.len());
    assert!(
        !members
            .iter()
            .any(|(name, _)| name.contains(OUTSIDE_RECORD)),
        "{:?}",
        members.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn without_a_scope_the_bundle_is_complete() -> TestResult {
    let operator = Operator::ready("complete")?;
    let sources = &operator.sources;
    let today = sources.today.to_string();
    let record = cve_record("CVE-2021-44228", "A record.", Some(10.0));
    let archive = baseline(&[record], BASELINE_MINIMUM)?;
    let checksum = format!("sha256:{}", sha256_hex(&archive));
    sources.records.publish_baseline(&today, archive);

    // No `--scope` and no `--out`: a complete bundle with the default name in the current folder.
    let key = operator.keys.private.display().to_string();
    let run = bundle(&operator.out, &["create", "--key", &key], &operator.env()?)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let names = listed(&operator.out)?;
    let [name] = names.as_slice() else {
        return Err(format!("one bundle and nothing else: {names:?}").into());
    };
    let entries = entries(&std::fs::read(operator.out.join(name))?)?;
    let manifest = manifest(&entries)?;
    // The Grype DB, KEV, EPSS, the CVE List baseline, `all.zip` and the end-of-life document.
    assert_layout(&entries, &manifest, 6);
    let created: Timestamp = manifest["created_at"]
        .as_str()
        .unwrap_or_default()
        .parse()?;
    let stamp = Offset::UTC.to_datetime(created).strftime("%Y%m%dT%H%M%SZ");
    assert_eq!(name, &format!("armoury-feed-bundle-{stamp}.tar"));
    assert_eq!(manifest["scope"], Value::Null);

    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "baseline");
    assert_eq!(cve_list["version"], today);
    assert_eq!(published(cve_list)?, midnight(&today)?);
    assert_eq!(cve_list["source"], sources.records.baseline_url(&today));
    assert_eq!(cve_list["files"][0]["checksum"], checksum);
    let paths: Vec<String> = listed_files(&manifest)
        .into_iter()
        .map(|(path, ..)| path)
        .collect();
    let tail = [
        format!("components/cve_list/{today}_all_CVEs_at_midnight.zip.zip"),
        "components/osv/all.zip".to_owned(),
        "components/end_of_life/products-full.json".to_owned(),
    ];
    assert_eq!(paths.get(3..), Some(tail.as_slice()));

    // OSV: the full mirror as served, with every record; its version is the newest `modified`.
    let osv = component(&manifest, "osv")?;
    let [_, _, (_, all_zip)] = sources.records.env();
    assert_eq!(osv["mode"], "full");
    assert_eq!(osv["source"], all_zip.unwrap_or_default());
    assert_eq!(osv["version"], "2026-12-11T09:00:00Z");
    assert_eq!(
        published(osv)?,
        "2026-12-11T09:00:00Z".parse::<Timestamp>()?
    );
    let members = zip_members(only_file(&entries, &manifest, "osv")?)?;
    let mut names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    let mut every = [SCOPE_RECORDS.as_slice(), &[OUTSIDE_RECORD]]
        .concat()
        .iter()
        .map(|id| format!("{id}.json"))
        .collect::<Vec<_>>();
    every.sort();
    assert_eq!(names, every);
    let fleet_calls: Vec<String> = sources
        .records
        .requests()
        .into_iter()
        .filter(|request| request.contains("/osv/v1/") || request.contains("_delta_"))
        .collect();
    assert!(fleet_calls.is_empty(), "{fleet_calls:?}");
    Ok(())
}

#[test]
fn a_current_base_carries_no_cve_list_file() -> TestResult {
    let operator = Operator::ready("current")?;
    let sources = &operator.sources;
    let today = sources.today.to_string();
    let (scope, _) = scope_file(&operator.work.path, "scope.json", &scope(sources.today))?;
    let (bundle, run) = operator.create(Some(&scope), &operator.env()?)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let entries = entries(&std::fs::read(bundle)?)?;
    let manifest = manifest(&entries)?;
    // The Grype DB, KEV, EPSS, the OSV zip and end of life: the instance has today's CVE List already.
    assert_layout(&entries, &manifest, 5);
    let cve_list = component(&manifest, "cve_list")?;
    assert_eq!(cve_list["kind"], "delta");
    assert_eq!(cve_list["base"], today);
    assert_eq!(cve_list["version"], today);
    assert_eq!(cve_list["files"], json!([]));
    let asked: Vec<String> = sources
        .records
        .requests()
        .into_iter()
        .filter(|request| request.contains("/releases/download/"))
        .collect();
    assert!(asked.is_empty(), "no CVE List request: {asked:?}");
    Ok(())
}
