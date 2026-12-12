//! Story 4.5 `armoury bundle create` refusals before any download (no database; stubs of the five
//! sources, the pinned cosign): an air-gapped instance, a bad scope and a missing key password.

use std::path::Path;

use serde_json::{Value, json};

use crate::blackbox::{
    TestResult,
    bundle::{
        KeyPair, Operator, bundle,
        sources::{scope, scope_file},
        with,
    },
};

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
    operator.assert_nothing_left(&run, "air-gapped")?;
    assert!(run.reason_holds(&["air-gapped"]), "{}", run.stderr);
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
        operator.assert_nothing_left(&run, &what)?;
        // Not "scope" alone: the workspace and the file name hold it too.
        assert!(
            run.reason_holds(&["the scope manifest"]),
            "{what}:\n{}",
            run.stderr
        );
        let requests = operator.sources.requests();
        assert!(requests.is_empty(), "{what}: no request: {requests:?}");
    }
    let missing = operator.work.path.join("missing.json");
    let (_, run) = operator.create(Some(&missing), &env)?;
    operator.assert_nothing_left(&run, "a scope file that does not exist")?;
    assert!(
        run.reason_holds(&["the scope manifest", "missing.json"]),
        "{}",
        run.stderr
    );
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
    operator.assert_nothing_left(&run, "no COSIGN_PASSWORD")?;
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
