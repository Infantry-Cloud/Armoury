//! Runs of the binary that end by themselves (`migrate`, `ledger`, a refused `serve`), each with
//! its own log and its own TMPDIR.

use std::{
    fs::File,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use super::{Settings, TestResult, closed_port, log_path};

/// A finished run: stdout and stderr are in `output`.
#[derive(Debug)]
pub struct Finished {
    pub code: Option<i32>,
    pub elapsed: Duration,
    pub output: String,
}

impl Settings {
    /// Runs `armoury serve` and expects it to exit by itself within `limit`, for a start-up refusal.
    pub fn serve_to_exit(&self, limit: Duration) -> TestResult<Finished> {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, closed_port()?));
        let feeds = log_path("serve").with_extension("feeds");
        let finished = run_to_exit(self.serve_command(addr, &feeds), "serve", limit);
        let _ = std::fs::remove_dir_all(feeds);
        finished
    }
}

/// Runs `command` to its exit with stdout and stderr in one log; kills it after `limit`.
pub(super) fn run_to_exit(
    mut command: Command,
    label: &str,
    limit: Duration,
) -> TestResult<Finished> {
    let log = log_path(label);
    // Its own TMPDIR, as `start` gives: a refused start sweeps the key folders of concurrent runs there.
    let temp = log.with_extension("tmp");
    std::fs::create_dir_all(&temp)?;
    if !command.get_envs().any(|(name, _)| name == "TMPDIR") {
        command.env("TMPDIR", &temp);
    }
    let finished = wait(command, label, limit, &log);
    let _ = std::fs::remove_dir_all(&temp);
    finished
}

fn wait(mut command: Command, label: &str, limit: Duration, log: &Path) -> TestResult<Finished> {
    let output = File::create(log)?;
    let started = Instant::now();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output)
        .spawn()?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > limit {
            child.kill()?;
            child.wait()?;
            let output = read_and_remove(log);
            return Err(
                format!("`armoury {label}` did not exit within {limit:?}:\n{output}").into(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(Finished {
        code: status.code(),
        elapsed: started.elapsed(),
        output: read_and_remove(log),
    })
}

pub(super) fn read_and_remove(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let _ = std::fs::remove_file(path);
    text
}
