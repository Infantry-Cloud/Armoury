//! Agent to control-plane protocol types, generated from `proto/agent/v1/agent.proto`.

/// Version 1 of the agent protocol (`armoury.agent.v1`).
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/armoury.agent.v1.rs"));
}

/// The agent port's fixed values, one copy for the agent and the control plane.
pub mod port {
    /// `POST` with an `EnrollRequest`; the one call without a client certificate.
    pub const ENROLL: &str = "/agent/v1/enroll";
    /// `POST` with a `RenewRequest`, over a connection with the client certificate.
    pub const RENEW: &str = "/agent/v1/renew";
    /// `POST` with a `ReportRequest`: the long-poll fallback of the report stream (Story 3.4).
    pub const REPORTS: &str = "/agent/v1/reports";
    /// The body type of each call and answer.
    pub const PROTOBUF: &str = "application/x-protobuf";
    /// The first part of a token: `armoury-enroll-v1.<random>.<CA fingerprint>`.
    pub const TOKEN_PREFIX: &str = "armoury-enroll-v1";
    /// The one DNS name of the port's certificate; the agent checks it, not the dialled address.
    pub const SERVER_NAME: &str = "agents.armoury.internal";
    /// The largest report message, 16 MiB.
    /// ponytail: one snapshot is one message, about 50 000 containers; split snapshots above that.
    pub const REPORT_LIMIT: usize = 16 << 20;
}
