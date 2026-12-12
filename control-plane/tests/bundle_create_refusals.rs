//! Story 4.5 `armoury bundle create` refusals (no database; stubs of the five sources, the pinned
//! cosign): a failed source or signature leaves nothing behind, and an air-gapped instance, a bad
//! scope or a missing key password refuses before any download.

use std::path::Path;

use serde_json::{Value, json};

use crate::blackbox::{
    TestResult,
    bundle::{
        KeyPair, Operator, Run, bundle, listed,
        sources::{scope, scope_file},
        with,
    },
    enrichment_stub::Tamper as Document,
    records_stub::{Tamper as Record, cve_record},
    records_zip::baseline,
    secret,
};

/// One way that `create` fails after it started.
struct Failure<'a> {
    what: &'a str,
    /// Turns the fault on and off again.
    fault: &'a dyn Fn(bool),
    scope: Option<&'a Path>,
    env: &'a [(String, String)],
    /// The reason line names one of these, with `detail`.
    names: &'a [&'a str],
    detail: &'a str,
    /// It fails before any request to a source.
    before_downloads: bool,
}

/// Asserts that `run` failed with a reason on stderr and left nothing in the output folder.
fn assert_nothing_left(operator: &Operator, run: &Run, what: &str) -> TestResult {
    assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stdout);
    let left = listed(&operator.out)?;
    assert!(
        left.is_empty(),
        "{what}: no bundle, no .partial file, no staging folder: {left:?}"
    );
    Ok(())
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
    let wrong_password = with(&env, "COSIGN_PASSWORD", Some(&secret()));
    let today = sources.today.to_string();
    let small = baseline(&[cve_record("CVE-2021-44228", "A record.", None)], 10)?;
    let none = |_: bool| {};
    let failures = [
        Failure {
            what: "KEV and EPSS answer HTTP 500",
            fault: &|on| sources.enrichment.fail(on),
            scope: Some(&good),
            env: &env,
            names: &["kev", "epss"],
            detail: "500",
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
            detail: "",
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
            what: "a CVE List delta is cut short",
            fault: &|on| sources.records.tamper(on.then_some(Record::Truncated)),
            scope: Some(&good),
            env: &env,
            names: &["cve_list"],
            detail: "",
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
            what: "an OSV record has a bad modified time",
            fault: &|on| sources.records.tamper(on.then_some(Record::BadModified)),
            scope: Some(&good),
            env: &env,
            names: &["osv"],
            detail: "modified",
            before_downloads: false,
        },
        Failure {
            what: "the key password is wrong",
            fault: &none,
            scope: Some(&good),
            env: &wrong_password,
            names: &["sign"],
            detail: "",
            before_downloads: true,
        },
    ];
    for failure in &failures {
        let asked = sources.requests().len();
        (failure.fault)(true);
        let (_, run) = operator.create(failure.scope, failure.env)?;
        (failure.fault)(false);
        assert_nothing_left(&operator, &run, failure.what)?;
        if failure.before_downloads {
            let requests = sources.requests();
            assert_eq!(
                requests.len(),
                asked,
                "{}: no request: {requests:?}",
                failure.what
            );
        }
        // One line names the component and the reason.
        let named = failure
            .names
            .iter()
            .any(|name| run.reason_holds(&[name, failure.detail]));
        assert!(
            named,
            "{}: {:?} on stderr:\n{}",
            failure.what, failure.names, run.stderr
        );
        let output = format!("{}{}", run.stdout, run.stderr);
        assert!(
            !output.contains(&operator.keys.password),
            "{}: the output holds the key password",
            failure.what
        );
    }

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

#[test]
fn air_gapped_refuses_to_create() -> TestResult {
    let operator = Operator::ready("airgapped")?;
    let env = operator.env()?;
    let (scope, _) = scope_file(
        &operator.work.path,
        "scope.json",
        &scope(operator.sources.day(2)?),
    )?;
    let air_gapped = with(&env, "ARMOURY_AIR_GAPPED", Some("true"));
    let (_, run) = operator.create(Some(&scope), &air_gapped)?;
    assert_nothing_left(&operator, &run, "air-gapped")?;
    let reason = run.stderr.to_lowercase();
    assert!(
        reason.contains("air-gapped") || reason.contains("air_gapped"),
        "{}",
        run.stderr
    );
    let requests = operator.sources.requests();
    assert!(requests.is_empty(), "no request: {requests:?}");

    // The control: the same command on a connected machine creates the bundle.
    let connected = with(&env, "ARMOURY_AIR_GAPPED", Some("false"));
    let (_, run) = operator.create(Some(&scope), &connected)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(())
}

#[test]
fn a_bad_scope_is_refused_before_any_download() -> TestResult {
    let operator = Operator::ready("badscope")?;
    let env = operator.env()?;
    let good = scope(operator.sources.day(2)?);
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut scope = good.clone();
        change(&mut scope);
        scope.to_string()
    };
    let purl = |purl: &str| json!([{ "package": { "purl": purl } }]);
    let cases = [
        ("is not JSON", "not a scope".to_owned()),
        (
            "has an unknown field",
            changed(&|scope| scope["registry"] = json!("registry.internal.example")),
        ),
        (
            "has a package with an unknown field",
            changed(&|scope| scope["packages"][0]["host"] = json!("registry.internal.example")),
        ),
        (
            "has a purl with qualifiers",
            changed(&|scope| scope["packages"] = purl("pkg:npm/lib@1.0.0?arch=x")),
        ),
        (
            "has a purl with a subpath",
            changed(&|scope| scope["packages"] = purl("pkg:npm/lib@1.0.0#sub")),
        ),
        (
            "has a purl without a version",
            changed(&|scope| scope["packages"] = purl("pkg:npm/lib")),
        ),
        (
            "has an ID that is a path",
            changed(&|scope| scope["vulnerability_ids"] = json!(["GO-2026-0001/../../outside"])),
        ),
        (
            "has an empty ID",
            changed(&|scope| scope["vulnerability_ids"] = json!([""])),
        ),
        (
            "has another format",
            changed(&|scope| scope["format"] = json!("armoury-feed-bundle")),
        ),
        (
            "has a later format version",
            changed(&|scope| scope["format_version"] = json!(2)),
        ),
        (
            "has an unknown OSV mode",
            changed(&|scope| scope["osv_mode"] = json!("mirror")),
        ),
        (
            "has a base that is not a date",
            changed(&|scope| scope["cve_list_base"] = json!("yesterday")),
        ),
    ];
    let path = operator.work.path.join("scope.json");
    for (what, text) in &cases {
        std::fs::write(&path, text)?;
        let (_, run) = operator.create(Some(&path), &env)?;
        let what = format!("a scope that {what}");
        assert_nothing_left(&operator, &run, &what)?;
        assert!(run.reason_holds(&["scope"]), "{what}:\n{}", run.stderr);
        let requests = operator.sources.requests();
        assert!(requests.is_empty(), "{what}: no request: {requests:?}");
    }
    let missing = operator.work.path.join("missing.json");
    let (_, run) = operator.create(Some(&missing), &env)?;
    assert_nothing_left(&operator, &run, "a scope file that does not exist")?;
    assert!(operator.sources.requests().is_empty());

    // The control: the unchanged scope creates the bundle.
    let (scope, _) = scope_file(&operator.work.path, "scope.json", &good)?;
    let (_, run) = operator.create(Some(&scope), &env)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(())
}

#[test]
fn create_needs_the_key_password_in_the_environment() -> TestResult {
    let operator = Operator::ready("nopassword")?;
    let env = operator.env()?;
    let (scope, _) = scope_file(
        &operator.work.path,
        "scope.json",
        &scope(operator.sources.day(2)?),
    )?;
    let (_, run) = operator.create(Some(&scope), &with(&env, "COSIGN_PASSWORD", None))?;
    assert_nothing_left(&operator, &run, "no COSIGN_PASSWORD")?;
    assert!(run.reason_holds(&["COSIGN_PASSWORD"]), "{}", run.stderr);
    let requests = operator.sources.requests();
    assert!(requests.is_empty(), "no request: {requests:?}");

    // An empty password is set: a key without a password signs, and its public key verifies.
    let open = KeyPair::generate(&operator.work.folder("open")?, "open", "")?;
    let out = operator.out.join("open.tar").display().to_string();
    let args = [
        "create",
        "--key",
        &open.private.display().to_string(),
        "--scope",
        &scope.display().to_string(),
        "--out",
        &out,
    ];
    let run = bundle(
        &operator.work.path,
        &args,
        &with(&env, "COSIGN_PASSWORD", Some("")),
    )?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let run = operator.verify(&open.public, Path::new(&out))?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(())
}
