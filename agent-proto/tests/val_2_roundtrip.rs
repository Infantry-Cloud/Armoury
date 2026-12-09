//! Acceptance test STORY-1.1 VAL-2 (AC-1, AC-5): agent.proto codegen produces a working prost type.
//! Story 3.2 replaced the unused `Heartbeat { agent_id }`, so the round trip uses a `Report`.

use agent_proto::v1::{Container, PodContainers, Report, Snapshot, report::Kind};
use prost::Message;

#[test]
fn val_2_generated_message_roundtrip() {
    let sent = Report {
        kind: Some(Kind::Snapshot(Snapshot {
            pods: vec![PodContainers {
                pod_uid: "val-2-pod".to_owned(),
                containers: vec![Container {
                    name: "main".to_owned(),
                    unresolved: true,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        })),
        ..Default::default()
    };

    let received = Report::decode(sent.encode_to_vec().as_slice())
        .expect("a Report encoded by prost decodes again");

    assert_eq!(received, sent);
}
