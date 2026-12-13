//! Story 4.5 `armoury bundle` as the operator runs it (no database; stubs of the five sources, the
//! pinned cosign): relative key paths, the report on stdout and logs on stderr, and an interruption.

use std::{
    io::Read,
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

use crate::blackbox::{
    TestResult,
    bundle::{
        Operator, bundle, cosign, cosign_only, listed,
        sources::{scope, scope_file},
    },
};

/// How long a stub answer waits: far longer than the test runs.
const SLOW: Duration = Duration::from_secs(120);
const WAIT: Duration = Duration::from_secs(60);

/// A running `bundle create`, killed and reaped when dropped: no early return leaves it behind.
struct Running(Child);

impl Running {
    /// Its stderr to the end, after it exited (it is killed when it runs still).
    fn stderr(&mut self) -> TestResult<String> {
        let _ = self.0.kill();
        self.0.wait()?;
        let mut stderr = String::new();
        if let Some(mut pipe) = self.0.stderr.take() {
            pipe.read_to_string(&mut stderr)?;
        }
        Ok(stderr)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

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
    let run = bundle(keys, &args, &cosign_only(&cosign()?))?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);

    // A key not named `*.key`: the command names no public key file, and never the signing key.
    std::fs::copy(&operator.keys.private, keys.join("signing.pem"))?;
    let other = operator.out.join("other.tar").display().to_string();
    let args = [
        "create",
        "--key",
        "signing.pem",
        "--scope",
        &scope,
        "--out",
        &other,
    ];
    let run = bundle(keys, &args, &operator.env()?)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let printed = run
        .stdout
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty());
    let expected = format!("armoury bundle verify --key <public key> {other}");
    assert_eq!(printed, Some(expected.as_str()), "{}", run.stdout);
    assert!(!run.stdout.contains("signing.pem"), "{}", run.stdout);
    Ok(())
}

#[test]
fn a_signal_during_a_download_leaves_nothing() -> TestResult {
    // SIGTERM and Ctrl-C.
    for signal in ["-TERM", "-INT"] {
        let operator = Operator::ready("interrupted")?;
        operator.sources.enrichment.delay(Some(SLOW));
        let mut running = downloading(&operator, false)?;
        stopped_clean(&operator, &mut running, signal)?;
    }
    Ok(())
}

#[test]
fn a_hangup_that_the_caller_ignores_does_not_stop_create() -> TestResult {
    // `nohup armoury bundle create`: a handler for SIGHUP would end a long run at a dropped session.
    let operator = Operator::ready("nohup")?;
    // KEV and EPSS answer only after the signal, so SIGHUP comes during the run.
    operator.sources.enrichment.hold(true);
    let mut running = downloading(&operator, true)?;
    signalled(&running, "-HUP")?;
    std::thread::sleep(Duration::from_millis(200));
    let after = running.0.try_wait()?;
    operator.sources.enrichment.hold(false);
    assert!(after.is_none(), "it runs on after SIGHUP: {after:?}");
    let status = exited(&mut running, "-HUP")?;
    let stderr = running.stderr()?;
    assert_eq!(status.code(), Some(0), "it runs on after SIGHUP: {stderr}");
    assert_eq!(listed(&operator.out)?, ["fleet.tar"], "{stderr}");
    Ok(())
}

/// `bundle create` once it asked KEV or EPSS (which the caller delays or holds), as `nohup` starts it
/// when `ignore_hangup`.
fn downloading(operator: &Operator, ignore_hangup: bool) -> TestResult<Running> {
    let sources = &operator.sources;
    let (scope, _) = scope_file(&operator.work.path, "scope.json", &scope(sources.day(2)?))?;
    let mut command = if ignore_hangup {
        // The shell ignores SIGHUP and becomes `armoury`, which inherits that.
        let mut shell = Command::new("/bin/sh");
        shell.args([
            "-c",
            r#"trap "" HUP; exec "$0" "$@""#,
            env!("CARGO_BIN_EXE_armoury"),
        ]);
        shell
    } else {
        Command::new(env!("CARGO_BIN_EXE_armoury"))
    };
    let child = command
        .env_clear()
        .envs(operator.env()?)
        .current_dir(&operator.work.path)
        .args(["bundle", "create", "--key"])
        .arg(&operator.keys.private)
        .arg("--scope")
        .arg(&scope)
        .arg("--out")
        .arg(operator.out.join("fleet.tar"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut running = Running(child);

    // A signal must arrive during the KEV or EPSS download, with the staging folder there.
    let started = Instant::now();
    let asked = loop {
        if !sources.enrichment.requests().is_empty() {
            break true;
        }
        if running.0.try_wait()?.is_some() || started.elapsed() > WAIT {
            break false;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if !asked {
        let stderr = running.stderr()?;
        return Err(format!("no download request before the signal:\n{stderr}").into());
    }
    assert!(
        !listed(&operator.out)?.is_empty(),
        "a staging folder while it downloads"
    );
    Ok(running)
}

fn signalled(running: &Running, signal: &str) -> TestResult {
    let pid = running.0.id().to_string();
    let killed = Command::new("kill").args([signal, &pid]).status()?;
    assert!(killed.success(), "kill {signal}");
    Ok(())
}

/// The exit of `bundle create` after `signal`, within `WAIT`.
fn exited(running: &mut Running, signal: &str) -> TestResult<ExitStatus> {
    let started = Instant::now();
    loop {
        if let Some(status) = running.0.try_wait()? {
            return Ok(status);
        }
        if started.elapsed() > WAIT {
            let stderr = running.stderr()?;
            return Err(format!("`bundle create` did not exit after {signal}:\n{stderr}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// After `signal`, `bundle create` exits with 1 by itself and leaves nothing.
fn stopped_clean(operator: &Operator, running: &mut Running, signal: &str) -> TestResult {
    signalled(running, signal)?;
    let status = exited(running, signal)?;
    let stderr = running.stderr()?;
    // It exits by itself, not by the signal, after removing what it staged.
    assert_eq!(status.code(), Some(1), "{signal}: {stderr}");
    assert!(stderr.contains("interrupted"), "{signal}: {stderr}");
    assert_eq!(listed(&operator.out)?, Vec::<String>::new(), "{signal}");
    Ok(())
}
