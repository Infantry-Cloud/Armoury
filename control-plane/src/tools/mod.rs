//! Tools capability: runs a pinned CLI (Syft, Grype, cosign) with a cleared environment, a timeout and stderr capture.

mod folder;

pub use folder::{RunFolder, steady, sweep};

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    time::{Duration, Instant},
};

use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

/// The stderr bytes kept: a tool's last words name its failure.
pub const STDERR_TAIL: usize = 4096;

/// One run of a tool; `env` is all the environment it gets, so no secret needs to be in `args`.
pub struct Invocation<'a> {
    pub program: &'a Path,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
    pub workdir: &'a Path,
}

/// A successful run: everything on stdout (stderr matters only on a failure), the time to spawn
/// the process and the time from the spawn call to its exit (the per-run cost, ARCH28 R11).
#[derive(Debug)]
pub struct Output {
    pub stdout: Vec<u8>,
    pub spawn: Duration,
    pub elapsed: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the tool did not start: {0}")]
    Spawn(std::io::Error),
    #[error("reading the tool's output failed: {0}")]
    Io(std::io::Error),
    #[error("the tool timed out after {} s and was killed", .0.as_secs())]
    TimedOut(Duration),
    #[error("the tool exited with {}: {stderr}", code.map_or_else(|| "a signal".to_owned(), |code| format!("status {code}")))]
    Exit { code: Option<i32>, stderr: String },
}

/// Runs the tool to its exit; past the timeout, or when the future is dropped, the tool is killed.
pub async fn run(invocation: Invocation<'_>) -> Result<Output, Error> {
    let started = Instant::now();
    let mut child = Command::new(invocation.program)
        .args(&invocation.args)
        .env_clear()
        .envs(invocation.env.iter().map(|(name, value)| (name, value)))
        .current_dir(invocation.workdir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(Error::Spawn)?;
    let spawn = started.elapsed();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let finished = async {
        let (stdout, stderr) = tokio::try_join!(read_all(stdout), read_tail(stderr))?;
        let status = child.wait().await.map_err(Error::Io)?;
        Ok::<(ExitStatus, Vec<u8>, String), Error>((status, stdout, stderr))
    };
    let (status, stdout, stderr) = match tokio::time::timeout(invocation.timeout, finished).await {
        Ok(finished) => finished?,
        Err(_) => {
            // Killed and reaped here, so nothing of the run outlives the timeout.
            let _ = child.kill().await;
            return Err(Error::TimedOut(invocation.timeout));
        }
    };
    if !status.success() {
        return Err(Error::Exit {
            code: status.code(),
            stderr,
        });
    }
    Ok(Output {
        stdout,
        spawn,
        elapsed: started.elapsed(),
    })
}

/// Whole milliseconds as a log number (tracing writes a `u128` as a string).
pub fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// The image's `name` on PATH, or `test_variable` (tests only); a missing tool fails each of its
/// jobs, not the start.
pub fn program_from_env(name: &str, test_variable: &str) -> PathBuf {
    let set = std::env::var(test_variable).unwrap_or_default();
    if !set.is_empty() {
        tracing::warn!(
            program = set,
            variable = test_variable,
            "a test-only tool is set"
        );
    }
    let program = if set.is_empty() { name } else { &set };
    let path = locate(program, std::env::var_os("PATH"));
    if !path.is_file() {
        tracing::warn!(tool = name, program = %path.display(), "the tool is not a file: its jobs fail until it is installed");
    }
    path
}

/// The full path of `program` on the control plane's own `PATH`, since the tool's cleared
/// environment has none; the name as given when it has a slash or is not found.
pub fn locate(program: &str, path: Option<OsString>) -> PathBuf {
    if program.contains('/') {
        return PathBuf::from(program);
    }
    path.iter()
        .flat_map(std::env::split_paths)
        .map(|folder| folder.join(program))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from(program))
}

async fn read_all(pipe: Option<impl AsyncRead + Unpin>) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    if let Some(mut pipe) = pipe {
        pipe.read_to_end(&mut bytes).await.map_err(Error::Io)?;
    }
    Ok(bytes)
}

/// Reads the pipe to its end and keeps only its last `STDERR_TAIL` bytes; after a cut, from the
/// first whole line, so a secret split at the cut leaves no fragment that redaction cannot match.
async fn read_tail(pipe: Option<impl AsyncRead + Unpin>) -> Result<String, Error> {
    let mut tail = Vec::new();
    let mut cut = false;
    if let Some(mut pipe) = pipe {
        let mut chunk = [0_u8; 8192];
        loop {
            let read = pipe.read(&mut chunk).await.map_err(Error::Io)?;
            let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
                break;
            };
            tail.extend_from_slice(bytes);
            let excess = tail.len().saturating_sub(STDERR_TAIL);
            cut |= excess > 0;
            tail.drain(..excess);
        }
    }
    if cut {
        let partial = tail
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(tail.len(), |at| at + 1);
        tail.drain(..partial);
    }
    Ok(String::from_utf8_lossy(&tail).into_owned())
}

#[cfg(test)]
mod tests;
