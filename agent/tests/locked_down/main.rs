//! Story 3.4 acceptance tests: the built `armoury-agent` binary as a black box in a locked-down
//! network. A fake Kubernetes API holds its identity Secret and its pods; a fake agent port and a fake
//! proxy record what the agent sends. Only the settings and the wire protocol of the spec are used.

mod agent;
mod kube;
mod pki;
mod port;
mod proxy;

mod bundle;
mod egress;
mod fallback;
mod settings;

use std::time::Duration;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// How long one step of the agent may take on a loaded runner.
const WITHIN: Duration = Duration::from_secs(30);

/// The agent's settings (Helm values `agent.*`).
const ADDRESS: &str = "ARMOURY_CONTROL_PLANE_ADDRESS";
const TOKEN: &str = "ARMOURY_ENROLLMENT_TOKEN";
const TRANSPORT: &str = "ARMOURY_AGENT_TRANSPORT";
const PROXY_URL: &str = "ARMOURY_PROXY_URL";
const CA_FILE: &str = "ARMOURY_CONTROL_PLANE_CA_FILE";

/// `result`, with the agent's log added to its error.
fn or_log<T>(result: TestResult<T>, agent: &agent::Agent) -> TestResult<T> {
    result.map_err(|error| format!("{error}\nthe agent logged:\n{}", agent.log()).into())
}
