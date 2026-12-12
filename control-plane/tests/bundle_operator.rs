//! Story 4.5 `armoury bundle` as the operator runs it (no database; stubs of the five sources, the
//! pinned cosign): relative key paths, the report on stdout and logs on stderr, and an interruption.

use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use crate::blackbox::{
    TestResult,
    bundle::{
        Operator, bundle, cosign, listed,
        sources::{scope, scope_file},
    },
};

/// How long a stub answer waits: far longer than the test runs.
const SLOW: Duration = Duration::from_secs(120);
const WAIT: Duration = Duration::from_secs(60);

#[test]
fn relative_key_paths_sign_and_the_printed_command_verifies() -> TestResult {
    let operator = Operator::ready("relative")?;
    let keys = operator.keys.private.parent().ok_or("a keys folder")?;
    let (scope, _) = scope_file(
        &operator.work.path,
        "scope.json",
        &scope(operator.sources.day(2)?),
    )?;
    let (scope, out) = (
        scope.display().to_string(),
        operator.out.join("relative.tar").display().to_string(),
    );
    let args = [
        "create",
        "--key",
        "operator.key",
        "--scope",
        &scope,
        "--out",
        &out,
    ];
    let run = bundle(keys, &args, &operator.env()?)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);

    // The report alone is on stdout; the bundle commands log JSON lines to stderr.
    assert!(run.stdout.starts_with("Created "), "{}", run.stdout);
    let warned = run
        .stderr
        .lines()
        .any(|line| line.starts_with('{') && line.contains("a test-only enrichment URL is set"));
    assert!(warned, "{}", run.stderr);

    let printed = run
        .stdout
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default();
    assert_eq!(
        printed,
        format!("armoury bundle verify --key operator.pub {out}")
    );
    let args: Vec<&str> = printed.split(' ').skip(2).collect();
    let env = [(
        "ARMOURY_TEST_COSIGN".to_owned(),
        cosign()?.display().to_string(),
    )];
    let run = bundle(keys, &args, &env)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(())
}

#[test]
fn sigterm_during_a_download_leaves_nothing() -> TestResult {
    let operator = Operator::ready("interrupted")?;
    let sources = &operator.sources;
    let (scope, _) = scope_file(&operator.work.path, "scope.json", &scope(sources.day(2)?))?;
    sources.enrichment.delay(Some(SLOW));
    let out = operator.out.join("fleet.tar");
    let mut child = Command::new(env!("CARGO_BIN_EXE_armoury"))
        .env_clear()
        .envs(operator.env()?)
        .current_dir(&operator.work.path)
        .args(["bundle", "create", "--key"])
        .arg(&operator.keys.private)
        .arg("--scope")
        .arg(&scope)
        .arg("--out")
        .arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;

    // The KEV or EPSS download has started: the staging folder is there.
    let started = Instant::now();
    while sources.enrichment.requests().is_empty() && started.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(20));
    }
    let staged = listed(&operator.out)?;
    let pid = child.id().to_string();
    let killed = Command::new("kill").args(["-TERM", &pid]).status()?;
    assert!(killed.success());
    assert!(!staged.is_empty(), "a staging folder while it downloads");

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > WAIT {
            child.kill()?;
            return Err("`bundle create` did not stop after SIGTERM".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .ok_or("stderr")?
        .read_to_string(&mut stderr)?;
    // It exits by itself, not by the signal, after removing what it staged.
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("interrupted"), "{stderr}");
    assert_eq!(listed(&operator.out)?, Vec::<String>::new());
    Ok(())
}
