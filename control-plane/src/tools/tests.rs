//! Unit tests of `tools::run` with shell-script fakes of a tool.

use std::{os::unix::fs::PermissionsExt, path::PathBuf, time::Instant};

use super::*;

/// A folder with an executable `tool` script holding `body`; removed by the caller.
fn fake(body: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("armoury-tools-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("tool");
    std::fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    folder
}

fn invocation<'a>(folder: &'a Path, program: &'a Path, timeout: Duration) -> Invocation<'a> {
    Invocation {
        program,
        args: vec!["registry:example/app".to_owned()],
        env: vec![("HOME".to_owned(), folder.display().to_string())],
        timeout,
        workdir: folder,
    }
}

#[tokio::test]
async fn only_the_given_environment_reaches_the_tool() {
    // The shell adds only its own PWD, OLDPWD and SHLVL; the test process's variables stay out.
    let folder = fake(r#"export -p; echo "args: $*"; pwd"#);
    let program = folder.join("tool");
    let output = run(invocation(&folder, &program, Duration::from_secs(10)))
        .await
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let exported: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("export ") || line.starts_with("declare -x "))
        .filter(|line| {
            !line.contains(" PWD=") && !line.contains(" OLDPWD") && !line.contains(" SHLVL=")
        })
        .collect();
    assert_eq!(exported.len(), 1, "{text}");
    assert!(exported[0].contains("HOME="), "{text}");
    assert!(text.contains("args: registry:example/app"), "{text}");
    let canonical = folder.canonicalize().unwrap();
    assert!(
        text.contains(&canonical.display().to_string()),
        "runs in the workdir: {text}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn stderr_is_captured_on_failure() {
    let folder = fake(
        "i=0; while [ $i -lt 600 ]; do echo \"line $i of a long log\" >&2; i=$((i+1)); done; echo 'the last words' >&2; exit 3",
    );
    let program = folder.join("tool");
    let error = run(invocation(&folder, &program, Duration::from_secs(10)))
        .await
        .unwrap_err();
    let Error::Exit { code, stderr } = error else {
        panic!("not an exit error: {error}");
    };
    assert_eq!(code, Some(3));
    assert!(stderr.len() <= STDERR_TAIL, "only the tail is kept");
    assert!(stderr.ends_with("the last words\n"), "{stderr}");
    assert!(!stderr.contains("line 0 "), "the head is dropped");
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn a_run_past_its_timeout_is_killed_and_reported() {
    let folder = fake("echo $$ > pid; exec /bin/sleep 30");
    let program = folder.join("tool");
    let started = Instant::now();
    let error = run(invocation(&folder, &program, Duration::from_millis(500)))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::TimedOut(_)), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "it does not wait for the tool"
    );
    let pid = std::fs::read_to_string(folder.join("pid")).unwrap();
    let alive = std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!alive.success(), "the tool process {pid} is gone");
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn a_missing_program_is_a_spawn_error() {
    let folder = fake("true");
    let program = folder.join("absent");
    let error = run(invocation(&folder, &program, Duration::from_secs(5)))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Spawn(_)), "{error}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_bare_name_is_located_on_the_given_path() {
    let folder = fake("true");
    let path = std::env::join_paths([PathBuf::from("/nonexistent"), folder.clone()]).unwrap();
    assert_eq!(locate("tool", Some(path.clone())), folder.join("tool"));
    assert_eq!(locate("absent", Some(path)), PathBuf::from("absent"));
    assert_eq!(locate("/opt/syft", None), PathBuf::from("/opt/syft"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn a_secret_cut_by_the_tail_leaves_no_fragment() {
    // The secret's first half falls before the 4096-byte cut, its second half after it.
    let folder = fake(
        "printf 'token=SECRETHALFONESECRETHALFTWO\\n' >&2; i=0; while [ $i -lt 4074 ]; do printf x >&2; i=$((i+1)); done; printf '\\nthe last words\\n' >&2; exit 1",
    );
    let program = folder.join("tool");
    let error = run(invocation(&folder, &program, Duration::from_secs(10)))
        .await
        .unwrap_err();
    let Error::Exit { stderr, .. } = error else {
        panic!("not an exit error: {error}");
    };
    assert!(
        !stderr.contains("TWO"),
        "a partial first line is dropped: {stderr:?}"
    );
    assert!(stderr.starts_with("xxx"), "{stderr:?}");
    assert!(stderr.ends_with("the last words\n"), "{stderr:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn dropping_a_running_run_kills_the_tool() {
    let folder = fake("echo $$ > pid; exec /bin/sleep 30");
    let program = folder.join("tool");
    let pid_file = folder.join("pid");
    let running = run(invocation(&folder, &program, Duration::from_secs(60)));
    // The outer timeout drops the run future, as an aborted job does.
    let _ = tokio::time::timeout(Duration::from_millis(500), running).await;
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    let started = Instant::now();
    let mut state = String::new();
    while started.elapsed() < Duration::from_secs(5) {
        let ps = std::process::Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", pid.trim()])
            .output()
            .unwrap();
        state = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
        // Gone, or killed and not yet reaped (a zombie).
        if state.is_empty() || state.starts_with('Z') {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        state.is_empty() || state.starts_with('Z'),
        "the tool process {pid} still runs: {state}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn elapsed_covers_the_run_and_spawn_is_part_of_it() {
    let folder = fake("/bin/sleep 0.3");
    let program = folder.join("tool");
    let output = run(invocation(&folder, &program, Duration::from_secs(10)))
        .await
        .unwrap();
    assert!(output.elapsed >= Duration::from_millis(300), "{output:?}");
    assert!(output.spawn <= output.elapsed, "{output:?}");
    assert!(output.spawn < Duration::from_millis(300), "{output:?}");
    std::fs::remove_dir_all(folder).unwrap();
}
