//! The running inventory's pure rules: digests, repeated containers, refused texts and the cursor.

use agent_proto::v1::Container;

use super::{
    page::{After, decode, encode},
    *,
};

const DIGEST: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn pod(uid: &str, containers: Vec<Container>) -> PodContainers {
    PodContainers {
        pod_uid: uid.to_owned(),
        namespace: "shop".to_owned(),
        pod: "web-0".to_owned(),
        workload_kind: "StatefulSet".to_owned(),
        workload_name: "web".to_owned(),
        containers,
        ..Default::default()
    }
}

fn container(name: &str, digest: &str, unresolved: bool) -> Container {
    Container {
        name: name.to_owned(),
        image: "registry.example/web:1".to_owned(),
        digest: digest.to_owned(),
        unresolved,
        ..Default::default()
    }
}

#[test]
fn only_a_sha256_digest_resolves_and_nothing_is_dropped() -> Result<(), Invalid> {
    let rows = sightings(&[pod(
        "uid",
        vec![
            container("ok", DIGEST, false),
            container("flagged", DIGEST, true),
            container("short", "sha256:abc", false),
            container("upper", &DIGEST.to_uppercase(), false),
            container("none", "", true),
        ],
    )])?;
    let digests: Vec<(&str, Option<&str>)> = rows
        .iter()
        .map(|row| (row.container.as_str(), row.digest.as_deref()))
        .collect();
    assert_eq!(
        digests,
        [
            ("flagged", None),
            ("none", None),
            ("ok", Some(DIGEST)),
            ("short", None),
            ("upper", None)
        ]
    );
    Ok(())
}

#[test]
fn a_repeated_container_keeps_the_last_and_a_bad_pod_is_refused() {
    let twice = sightings(&[
        pod("uid", vec![container("app", "", true)]),
        pod("uid", vec![container("app", DIGEST, false)]),
    ]);
    assert_eq!(twice.map(|rows| rows.len()), Ok(1));
    assert_eq!(
        sightings(&[pod("", vec![])]),
        Err(Invalid("a pod without a UID"))
    );
    let nul = sightings(&[pod("uid", vec![container("a\0b", "", true)])]);
    assert_eq!(nul, Err(Invalid("a text holds NUL")));
}

#[test]
fn a_cursor_reads_back_and_anything_else_is_refused() {
    let after = After {
        namespace: "shop".to_owned(),
        pod: "web-0".to_owned(),
        container: "app".to_owned(),
        id: 7,
    };
    let cursor = encode(&after).unwrap_or_default();
    assert_eq!(decode(&cursor), Some(after));
    for bad in ["", "not a cursor", "W10", "eyJpZCI6MH0"] {
        assert_eq!(decode(bad), None, "{bad}");
    }
}
