//! Story 4.10: a cosign that writes down each call (arguments, environment, Docker config), can
//! hold or refuse `verify` or fail `version`, and runs the real cosign otherwise; and a proxy that
//! records each request that reaches it.

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use super::super::{
    TestResult,
    bundle::{Workspace, cosign},
    checkpoints::key::COSIGN,
};

/// One call of the watched cosign.
#[derive(Clone, Debug)]
pub struct Call {
    pub arguments: Vec<String>,
    /// The environment that the control plane gave the call.
    pub environment: BTreeMap<String, String>,
    /// The text of `$DOCKER_CONFIG/config.json` at the call.
    pub docker_config: Option<String>,
    /// `ls -ld` of the Docker config folder and `ls -l` of the file in it, at the call.
    pub modes: Vec<String>,
}

impl Call {
    /// The value after `flag`, or of `flag=value`.
    pub fn flag(&self, flag: &str) -> Option<&str> {
        let prefix = format!("{flag}=");
        self.arguments.iter().enumerate().find_map(|(at, each)| {
            if each == flag {
                return self.arguments.get(at + 1).map(String::as_str);
            }
            each.strip_prefix(&prefix)
        })
    }

    pub fn variable(&self, name: &str) -> Option<&str> {
        self.environment.get(name).map(String::as_str)
    }
}

pub struct WatchedCosign {
    pub path: PathBuf,
    seen: PathBuf,
}

impl WatchedCosign {
    pub fn create(work: &Workspace) -> TestResult<Self> {
        let seen = work.folder("cosign-watched")?;
        let path = seen.join("cosign");
        // NOTE: built-ins, `/bin/ls`, `/bin/sleep` and `/bin/mv` only: cosign runs with a cleared environment and
        // no `PATH`. The arguments file comes last and whole: `calls` lists a call by it.
        let script = format!(
            r#"#!/bin/sh
seen='{seen}'
call="$seen/call-$$"
export -p > "$call.environment"
if [ -n "$DOCKER_CONFIG" ] && [ -r "$DOCKER_CONFIG/config.json" ]; then
  while IFS= read -r line || [ -n "$line" ]; do echo "$line"; done < "$DOCKER_CONFIG/config.json" > "$call.config"
  /bin/ls -ld "$DOCKER_CONFIG" "$DOCKER_CONFIG/config.json" > "$call.modes"
fi
for argument in "$@"; do echo "$argument"; done > "$call.draft"
/bin/mv "$call.draft" "$call.arguments"
if [ "$1" = version ] && [ -e "$seen/no-version" ]; then
  echo 'Error: cosign could not start' >&2
  exit 1
fi
if [ "$1" = verify ]; then
  while [ -e "$seen/hold" ]; do /bin/sleep 0.1; done
  if [ -e "$seen/refuse" ]; then
    while IFS= read -r line || [ -n "$line" ]; do echo "$line" >&2; done < "$seen/refuse"
    read -r status < "$seen/refuse-status"
    exit "$status"
  fi
  if [ -e "$seen/proxy" ]; then
    read -r proxy < "$seen/proxy"
    HTTPS_PROXY="$proxy"; HTTP_PROXY="$proxy"; export HTTPS_PROXY HTTP_PROXY
  fi
fi
exec '{real}' "$@"
"#,
            seen = seen.display(),
            real = cosign()?.display()
        );
        std::fs::write(&path, script)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        Ok(Self { path, seen })
    }

    /// The `serve` setting that makes the control plane run this cosign.
    pub fn env(&self) -> (&'static str, Option<String>) {
        (COSIGN, Some(self.path.display().to_string()))
    }

    /// While true, each `verify` waits before it runs.
    pub fn hold(&self, hold: bool) -> TestResult {
        self.flag("hold", hold.then_some(""))
    }

    /// From now on `verify` writes `stderr` and exits with `status`, without the real cosign.
    pub fn refuse(&self, status: i32, stderr: &str) -> TestResult {
        self.flag("refuse-status", Some(&format!("{status}\n")))?;
        self.flag("refuse", Some(stderr))
    }

    /// While true, `version` exits 1; the control plane reads the version once, at its start.
    pub fn without_version(&self, broken: bool) -> TestResult {
        self.flag("no-version", broken.then_some(""))
    }

    /// `verify` runs the real cosign again.
    pub fn allow(&self) -> TestResult {
        self.flag("refuse", None)
    }

    /// Each `verify` gets `proxy` as its HTTP and HTTPS proxy, in place of the control plane's.
    pub fn through(&self, proxy: &str) -> TestResult {
        self.flag("proxy", Some(&format!("{proxy}\n")))
    }

    fn flag(&self, name: &str, text: Option<&str>) -> TestResult {
        let (flag, draft) = (self.seen.join(name), self.seen.join(format!("{name}.next")));
        match text {
            // Renamed into place, so a call never reads half a file.
            Some(text) => {
                std::fs::write(&draft, text)?;
                std::fs::rename(&draft, &flag)?;
            }
            None if flag.exists() => std::fs::remove_file(flag)?,
            None => {}
        }
        Ok(())
    }

    /// Every call so far whose first argument is `command`, oldest first.
    pub fn calls(&self, command: &str) -> TestResult<Vec<Call>> {
        let mut calls = Vec::new();
        for entry in std::fs::read_dir(&self.seen)? {
            let path = entry?.path();
            if path.extension().is_none_or(|kind| kind != "arguments") {
                continue;
            }
            let made = std::fs::metadata(&path)?.modified()?;
            let arguments: Vec<String> = std::fs::read_to_string(&path)?
                .lines()
                .map(str::to_owned)
                .collect();
            if arguments.first().map(String::as_str) != Some(command) {
                continue;
            }
            let environment = std::fs::read_to_string(path.with_extension("environment"))?;
            calls.push((
                made,
                Call {
                    arguments,
                    environment: exported(&environment),
                    docker_config: std::fs::read_to_string(path.with_extension("config")).ok(),
                    modes: std::fs::read_to_string(path.with_extension("modes"))
                        .unwrap_or_default()
                        .lines()
                        .filter_map(|line| Some(line.split_whitespace().next()?.to_owned()))
                        .collect(),
                },
            ));
        }
        calls.sort_by_key(|(made, _)| *made);
        Ok(calls.into_iter().map(|(_, call)| call).collect())
    }

    /// Every `verify` call so far.
    pub fn verifications(&self) -> TestResult<Vec<Call>> {
        self.calls("verify")
    }
}

/// The variables of `export -p` output, without the ones that the shell sets by itself.
fn exported(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line
                .strip_prefix("export ")
                .or_else(|| line.strip_prefix("declare -x "))?;
            let (name, value) = line.split_once('=')?;
            let value = value.trim_matches(|quote| quote == '"' || quote == '\'');
            Some((name.to_owned(), value.to_owned()))
        })
        .filter(|(name, _)| !["PWD", "OLDPWD", "SHLVL", "_"].contains(&name.as_str()))
        .collect()
}

/// An HTTP proxy that refuses every request with 502 and writes its first line down.
pub struct Recorder {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Recorder {
    /// Starts the proxy; the thread ends with the test process.
    pub fn start() -> TestResult<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut line = String::new();
                if let Ok(reader) = stream.try_clone() {
                    let _ = BufReader::new(reader).read_line(&mut line);
                }
                shared
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(line.trim().to_owned());
                let refusal =
                    "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(refusal.as_bytes());
            }
        });
        Ok(Self { addr, seen })
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// The first line of each request so far, for example `CONNECT rekor.sigstore.dev:443 HTTP/1.1`.
    pub fn requests(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
