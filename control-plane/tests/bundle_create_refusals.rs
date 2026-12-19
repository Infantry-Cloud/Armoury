//! Story 4.5 `armoury bundle create` failures after it started (no database; stubs of the six
//! sources, the pinned cosign): a failed source, signature or tar write leaves nothing behind, and an
//! existing `--out` is kept; `bundle_create_preconditions` has the refusals before any download.

use std::path::Path;

use serde_json::json;

use crate::blackbox::{
    TestResult,
    bundle::{
        Operator, listed,
        sources::{scope, scope_file},
        with,
    },
    enrichment_stub::Tamper as Document,
    records_stub::{Tamper as Record, cve_record},
    records_zip::{baseline, delta},
    secret,
};

/// One way that `create` fails after it started.
struct Failure<'a> {
    what: &'a str,
    /// Turns the fault on and off again.
    fault: &'a dyn Fn(bool),
    scope: Option<&'a Path>,
    env: &'a [(String, String)],
    /// The reason line starts with one of these (a component, or `sign`), and holds `detail`.
    names: &'a [&'a str],
    /// A part of the reason's own text; never empty.
    detail: &'a str,
    /// It fails before any request to a source.
    before_downloads: bool,
}

#[test]
fn a_failed_source_leaves_no_bundle() -> TestResult {
    let operator = Operator::ready("failed")?;
    let sources = &operator.sources;
    let env = operator.env()?;
    let folder = &operator.work.path;
    let (good, _) = scope_file(folder, "scope.json", &scope(sources.day(2)?))?;
    // A base three days old: its delta is not published, and only yesterday's may be missing.
    let three_ago = sources.day(3)?.to_string();
    let (stale, _) = scope_file(folder, "stale.json", &scope(sources.day(3)?))?;
    // The base's delta published and the next one, not yesterday's, missing: a gap inside the list.
    let two_ago = sources.day(2)?.to_string();
    let two_ago_delta = sources.records.delta_bytes(&two_ago);
    assert!(
        !two_ago_delta.is_empty(),
        "the delta of {two_ago} is published"
    );
    let empty_delta = delta(&[])?;
    let gap = |on: bool| {
        if on {
            sources
                .records
                .publish_delta(&three_ago, empty_delta.clone());
            sources.records.withdraw_delta(&two_ago);
        } else {
            sources.records.withdraw_delta(&three_ago);
            sources
                .records
                .publish_delta(&two_ago, two_ago_delta.clone());
        }
    };
    let wrong_password = with(&env, "COSIGN_PASSWORD", Some(&secret()));
    // A fleet scope of IDs only (no querybatch), and a full-mode scope (`all.zip`).
    let mut ids_only = scope(sources.day(2)?);
    ids_only["packages"] = json!([]);
    let (ids_only, _) = scope_file(folder, "ids.json", &ids_only)?;
    let mut full = scope(sources.day(2)?);
    full["osv_mode"] = json!("full");
    full["packages"] = json!([]);
    full["vulnerability_ids"] = json!([]);
    let (full, _) = scope_file(folder, "full.json", &full)?;
    // Yesterday's delta only (no OSV request), and the packages with a current base (no CVE List request).
    let mut yesterday = scope(sources.day(1)?);
    yesterday["packages"] = json!([]);
    yesterday["vulnerability_ids"] = json!([]);
    let (yesterday, _) = scope_file(folder, "yesterday.json", &yesterday)?;
    let mut packages = scope(sources.today);
    packages["vulnerability_ids"] = json!([]);
    let (packages, _) = scope_file(folder, "packages.json", &packages)?;
    // The scope's IDs with a current base: the only requests are the record GETs.
    let mut records = scope(sources.today);
    records["packages"] = json!([]);
    let (records, _) = scope_file(folder, "records.json", &records)?;
    let today = sources.today.to_string();
    let records_fail = |on: bool| sources.records.fail(on);
    let small = baseline(&[cve_record("CVE-2021-44228", "A record.", None)], 10)?;
    let none = |_: bool| {};
    let failures = [
        Failure {
            what: "KEV, EPSS and end of life answer HTTP 500",
            fault: &|on| sources.enrichment.fail(on),
            scope: Some(&good),
            env: &env,
            names: &["kev", "epss", "end_of_life"],
            detail: "500",
            before_downloads: false,
        },
        Failure {
            what: "the KEV count is not its number of entries",
            fault: &|on| {
                sources
                    .enrichment
                    .tamper(on.then_some(Document::CountMismatch))
            },
            scope: Some(&good),
            env: &env,
            names: &["kev"],
            detail: "its count",
            before_downloads: false,
        },
        Failure {
            what: "an EPSS score is out of range",
            fault: &|on| {
                sources
                    .enrichment
                    .tamper(on.then_some(Document::OutOfRange))
            },
            scope: Some(&good),
            env: &env,
            names: &["epss"],
            detail: "has a value outside [0, 1]",
            before_downloads: false,
        },
        Failure {
            what: "the end-of-life document is schema 2.x",
            fault: &|on| sources.enrichment.tamper(on.then_some(Document::SchemaTwo)),
            scope: Some(&good),
            env: &env,
            names: &["end_of_life"],
            detail: "is not 1.x",
            before_downloads: false,
        },
        Failure {
            what: "the Grype DB archive does not match the listed checksum",
            fault: &|on| sources.grype.tamper(on),
            scope: Some(&good),
            env: &env,
            names: &["grype_db"],
            detail: "checksum",
            before_downloads: false,
        },
        Failure {
            what: "an older CVE List delta is missing",
            fault: &none,
            scope: Some(&stale),
            env: &env,
            names: &["cve_list"],
            detail: &three_ago,
            before_downloads: false,
        },
        Failure {
            what: "a delta between the base and yesterday is missing",
            fault: &gap,
            scope: Some(&stale),
            env: &env,
            names: &["cve_list"],
            detail: &two_ago,
            before_downloads: false,
        },
        Failure {
            what: "a CVE List delta is cut short",
            fault: &|on| sources.records.tamper(on.then_some(Record::Truncated)),
            scope: Some(&good),
            env: &env,
            names: &["cve_list"],
            detail: "the archive is not readable",
            before_downloads: false,
        },
        Failure {
            what: "the baseline has fewer records than the minimum",
            fault: &|on| {
                if on {
                    sources.records.publish_baseline(&today, small.clone());
                }
            },
            scope: None,
            env: &env,
            names: &["cve_list"],
            detail: "fewer than",
            before_downloads: false,
        },
        Failure {
            what: "yesterday's CVE List delta answers HTTP 500",
            fault: &records_fail,
            scope: Some(&yesterday),
            env: &env,
            names: &["cve_list"],
            detail: "HTTP 500",
            before_downloads: false,
        },
        Failure {
            what: "today's CVE List baseline answers HTTP 500",
            fault: &|on| sources.records.fail_baseline(&today, on),
            scope: None,
            env: &env,
            names: &["cve_list"],
            detail: "HTTP 500",
            before_downloads: false,
        },
        Failure {
            what: "the OSV querybatch answers HTTP 500",
            fault: &records_fail,
            scope: Some(&packages),
            env: &env,
            names: &["osv"],
            detail: "HTTP 500",
            before_downloads: false,
        },
        Failure {
            what: "an OSV record GET answers HTTP 500",
            fault: &records_fail,
            scope: Some(&records),
            env: &env,
            names: &["osv"],
            detail: "HTTP 500",
            before_downloads: false,
        },
        Failure {
            what: "an OSV listing has a bad modified time",
            fault: &|on| sources.records.tamper(on.then_some(Record::BadModified)),
            scope: Some(&packages),
            env: &env,
            names: &["osv"],
            detail: "the modified \"yesterday\" of ",
            before_downloads: false,
        },
        Failure {
            what: "an OSV record has a bad modified time",
            fault: &|on| sources.records.tamper(on.then_some(Record::BadModified)),
            scope: Some(&ids_only),
            env: &env,
            names: &["osv"],
            detail: "its modified \"yesterday\" is not a time",
            before_downloads: false,
        },
        Failure {
            what: "OSV lists an ID that is no safe ID",
            fault: &|on| sources.records.tamper(on.then_some(Record::UnsafeId)),
            scope: Some(&good),
            env: &env,
            names: &["osv"],
            detail: "which is not a safe ID",
            before_downloads: false,
        },
        Failure {
            what: "OSV serves a record whose own ID is no safe ID",
            fault: &|on| sources.records.tamper(on.then_some(Record::UnsafeId)),
            scope: Some(&ids_only),
            env: &env,
            names: &["osv"],
            detail: "has no safe ID",
            before_downloads: false,
        },
        Failure {
            what: "the OSV mirror holds one ID twice",
            fault: &|on| sources.records.tamper(on.then_some(Record::Repeated)),
            scope: Some(&full),
            env: &env,
            names: &["osv"],
            detail: "listed twice",
            before_downloads: false,
        },
        Failure {
            what: "the key password is wrong",
            fault: &none,
            scope: Some(&good),
            env: &wrong_password,
            names: &["sign"],
            // cosign's own words (pinned): the key did not decrypt.
            detail: "decryption failed",
            before_downloads: true,
        },
    ];
    for failure in &failures {
        let asked = sources.requests().len();
        (failure.fault)(true);
        let (_, run) = operator.create(failure.scope, failure.env)?;
        (failure.fault)(false);
        operator.assert_nothing_left(&run, failure.what)?;
        if failure.before_downloads {
            let requests = sources.requests();
            assert_eq!(
                requests.len(),
                asked,
                "{}: no request: {requests:?}",
                failure.what
            );
        }
        // The one reason line starts with the component and holds the reason.
        assert!(!failure.detail.is_empty(), "{}", failure.what);
        let named = failure.names.iter().any(|name| {
            matches!(run.reasons().as_slice(), [reason]
                if reason.starts_with(&format!("{name}: ")) && reason.contains(failure.detail))
        });
        assert!(
            named,
            "{}: {:?} with {:?} on stderr:\n{}",
            failure.what, failure.names, failure.detail, run.stderr
        );
        let output = format!("{}{}", run.stdout, run.stderr);
        // The operator's password, and the one this run gave cosign (another in the wrong-password row).
        let given = failure
            .env
            .iter()
            .filter(|(name, _)| name == "COSIGN_PASSWORD")
            .map(|(_, value)| value.as_str());
        for password in given.chain([operator.keys.password.as_str()]) {
            assert!(!password.is_empty(), "{}: an empty password", failure.what);
            assert!(
                !output.contains(password),
                "{}: the output holds a key password",
                failure.what
            );
        }
    }

    // A folder in the way of `<out>.partial`: the tar is not written, and only that folder stays.
    let partial = operator.out.join("fleet.tar.partial");
    std::fs::create_dir(&partial)?;
    let (bundle, run) = operator.create(Some(&good), &env)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stderr);
    let writing = format!("{}: writing the bundle failed", bundle.display());
    assert!(
        matches!(run.reasons().as_slice(), [reason] if reason.starts_with(&writing)),
        "{writing}:\n{}",
        run.stderr
    );
    assert_eq!(listed(&operator.out)?, ["fleet.tar.partial"]);
    std::fs::remove_dir(&partial)?;

    // The control: with no fault, the same command writes the bundle and only the bundle.
    let (bundle, run) = operator.create(Some(&good), &env)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(listed(&operator.out)?, ["fleet.tar"]);

    // Again to the same `--out`: refused, and the first bundle is unchanged.
    let first = std::fs::read(&bundle)?;
    let (_, run) = operator.create(Some(&good), &env)?;
    let named = bundle.display().to_string();
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(run.reason_holds(&[&named, "exists"]), "{}", run.stderr);
    assert_eq!(std::fs::read(&bundle)?, first);
    assert_eq!(listed(&operator.out)?, ["fleet.tar"]);
    Ok(())
}
