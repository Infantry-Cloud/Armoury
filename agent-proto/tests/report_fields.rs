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
    let service = pool
        .get_service_by_name(&format!("{PACKAGE}.AgentReports"))
        .expect("agent.proto has the service AgentReports");
    let report = service
        .methods()
        .find(|method| method.name() == "Report")
        .expect("AgentReports has the method Report");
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
    // A new field must not carry what only the control plane derives, or name the cluster.
    for field in &found {
        let lower = field.to_lowercase();
        for word in [
            "sbom", "package", "finding", "scan", "vulnerab", "cve", "cluster",
        ] {
            assert!(!lower.contains(word), "{field} names {word}");
        }
    }
}
