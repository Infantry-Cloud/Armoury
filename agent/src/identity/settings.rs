//! The agent's settings from its environment (Helm values `agent.*`); `Debug` never shows the token.

pub const ADDRESS: &str = "ARMOURY_CONTROL_PLANE_ADDRESS";
pub const TOKEN: &str = "ARMOURY_ENROLLMENT_TOKEN";
const SECRET: &str = "ARMOURY_IDENTITY_SECRET";

#[derive(Clone)]
pub struct Settings {
    /// `host:port` of the agent port; `None` until the chart sets `agent.controlPlane.address`.
    pub address: Option<String>,
    pub(super) token: Option<String>,
    pub secret: String,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("address", &self.address)
            .field("token", &self.token.as_ref().map(|_| "[set]"))
            .field("secret", &self.secret)
            .finish()
    }
}

impl Settings {
    pub fn from_env() -> Self {
        let read = |name| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            address: read(ADDRESS),
            token: read(TOKEN),
            secret: read(SECRET).unwrap_or_else(|| "armoury-agent-credentials".to_owned()),
        }
    }
}
