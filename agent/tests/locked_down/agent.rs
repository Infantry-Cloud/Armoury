//! Runs the built `armoury-agent` binary with only the settings a test names; nothing leaks in from
//! the caller's environment. Its log (JSON lines) goes to a file.

use std::{
    fs::File,
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::{TestResult, WITHIN, kube::Kube};

/// A running agent; dropping it stops the process.
pub struct Agent {
    child: Child,
    log: PathBuf,
}

impl Agent {
    /// Starts the agent against the fake Kubernetes API `kube` with `env` as its settings.
    pub fn start(kube: &Kube, env: &[(&str, &str)]) -> TestResult<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        // The process ID too: tests run in parallel processes and can start in the same clock tick.
        let name = format!("armoury-agent-{}-{nanos}.log", std::process::id());
        let log = std::env::temp_dir().join(name);
        let output = File::create(&log)?;
        let child = Command::new(env!("CARGO_BIN_EXE_armoury-agent"))
            .env_clear()
            .env("KUBECONFIG", &kube.kubeconfig)
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .spawn()?;
        Ok(Self { child, log })
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Waits until the agent logs at ERROR: it gave up on something that only an admin can fix.
    pub async fn logged_error(&self) -> TestResult<String> {
        let started = Instant::now();
        loop {
            let log = self.log();
            let error = log.lines().find(|line| line.contains(r#""level":"ERROR""#));
            if let Some(error) = error {
                return Ok(error.to_owned());
            }
            if started.elapsed() > WITHIN {
                return Err(format!("no ERROR line within {WITHIN:?}:\n{log}").into());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The exit status when the agent exits by itself within `limit`.
    pub async fn exits_within(&mut self, limit: Duration) -> TestResult<Option<ExitStatus>> {
        let started = Instant::now();
        while started.elapsed() < limit {
            if let Some(status) = self.child.try_wait()? {
                return Ok(Some(status));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(None)
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.log);
    }
}
