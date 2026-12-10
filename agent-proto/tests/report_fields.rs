//! Story 3.2 (AC 5, ARCH31, NFR12): the report stream carries running digests and workload locations
//! only, and no cluster: the cluster of a report comes from the client certificate.

use std::collections::BTreeSet;

use prost_reflect::{DescriptorPool, Kind, MessageDescriptor};

const PACKAGE: &str = "armoury.agent.v1";

fn pool() -> Result<DescriptorPool, protox::Error> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../proto");
    let mut compiler = protox::Compiler::new([root])?;
    compiler.open_file("agent/v1/agent.proto")?;
    Ok(compiler.descriptor_pool())
}

/// `Message.field` for every field of `message` and of each message it reaches.
fn fields(message: &MessageDescriptor, seen: &mut BTreeSet<String>, out: &mut BTreeSet<String>) {
    if !seen.insert(message.full_name().to_owned()) {
        return;
    }
    for field in message.fields() {
        out.insert(format!("{}.{}", message.name(), field.name()));
        if let Kind::Message(inner) = field.kind() {
            fields(&inner, seen, out);
        }
    }
}

#[test]
fn the_report_carries_only_locations_and_digests() {
    let pool = pool().expect("agent.proto compiles");
    let services: Vec<String> = (pool.services())
        .filter(|service| service.package_name() == PACKAGE)
        .map(|service| service.name().to_owned())
        .collect();
    assert_eq!(services, ["AgentReports"], "the one gRPC service");
    let service = pool
        .get_service_by_name(&format!("{PACKAGE}.AgentReports"))
        .expect("agent.proto has the service AgentReports");
    let methods: Vec<String> = service.methods().map(|m| m.name().to_owned()).collect();
    assert_eq!(methods, ["Report"], "the one call of AgentReports");
    let report = service.methods().next().expect("the method Report");
    assert!(
        report.is_client_streaming(),
        "the agent streams its reports"
    );
    assert!(
        !report.is_server_streaming(),
        "one receipt answers the stream"
    );

    let mut seen = BTreeSet::new();
    let mut found = BTreeSet::new();
    fields(&report.input(), &mut seen, &mut found);
    fields(&report.output(), &mut seen, &mut found);
    let expected: BTreeSet<String> = [
        "Report.snapshot",
        "Report.delta",
        "Report.heartbeat",
        "Snapshot.pods",
        "Delta.upserted",
        "Delta.removed_pod_uids",
        "PodContainers.pod_uid",
        "PodContainers.namespace",
        "PodContainers.pod",
        "PodContainers.workload_kind",
        "PodContainers.workload_name",
        "PodContainers.containers",
        "Container.name",
        "Container.image",
        "Container.digest",
        "Container.unresolved",
    ]
    .map(str::to_owned)
    .into();
    assert_eq!(
        found, expected,
        "the fields that a report and its receipt carry"
    );
    assert_eq!(report.output().name(), "ReportReceipt");
    // No message of the package, report or not, may carry what only the control plane derives or
    // name the cluster: enrol and renew answers ride the same port. A new message or field fails here.
    let mut every = BTreeSet::new();
    for message in pool.all_messages().filter(|m| m.package_name() == PACKAGE) {
        every.insert(message.name().to_owned());
        fields(&message, &mut BTreeSet::new(), &mut every);
    }
    let identity = [
        "EnrollRequest",
        "EnrollRequest.token",
        "EnrollRequest.csr_der",
        "RenewRequest",
        "RenewRequest.csr_der",
        "IdentityResponse",
        "IdentityResponse.certificate_der",
        "IdentityResponse.ca_der",
        "IdentityResponse.not_after",
        "IdentityError",
        "IdentityError.code",
    ];
    let reports = [
        "Report",
        "Snapshot",
        "Delta",
        "Heartbeat",
        "PodContainers",
        "Container",
        "ReportReceipt",
    ];
    // Story 3.4: the long-poll fallback wraps the same `Report` with its session.
    let long_poll = [
        "ReportRequest",
        "ReportRequest.session",
        "ReportRequest.report",
        "ReportResponse",
        "ReportResponse.session",
    ];
    let whole: BTreeSet<String> = (identity.iter().chain(&reports).chain(&long_poll))
        .map(|name| (*name).to_owned())
        .chain(expected)
        .collect();
    assert_eq!(every, whole, "the messages and fields of {PACKAGE}");
    let enums: Vec<String> = (pool.all_enums())
        .filter(|e| e.package_name() == PACKAGE)
        .map(|e| e.name().to_owned())
        .collect();
    assert_eq!(enums, ["IdentityErrorCode"], "the enums of {PACKAGE}");
    let values = (pool.all_enums())
        .filter(|e| e.package_name() == PACKAGE)
        .flat_map(|e| e.values().map(|v| v.name().to_owned()).collect::<Vec<_>>());
    for name in every.into_iter().chain(values) {
        let lower = name.to_lowercase();
        for word in [
            "sbom", "package", "finding", "scan", "vulnerab", "cve", "cluster",
        ] {
            assert!(!lower.contains(word), "{name} names {word}");
        }
    }
}
