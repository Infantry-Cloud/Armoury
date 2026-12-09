//! The running inventory's pure rules: digests, repeated containers, refused texts and the cursor.

use agent_proto::v1::Container;

use super::{
    page::{After, decode, encode},
    *,
};

const TOO_LONG: Invalid = Invalid("a text is too long");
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
    let digests = twice.map(|rows| rows.into_iter().map(|row| row.digest).collect::<Vec<_>>());
    assert_eq!(
        digests,
        Ok(vec![Some(DIGEST.to_owned())]),
        "one row, the last"
    );
    assert_eq!(
        sightings(&[pod("", vec![])]),
        Err(Invalid("a pod without a UID"))
    );
    let nul = sightings(&[pod("uid", vec![container("a\0b", "", true)])]);
    assert_eq!(nul, Err(Invalid("a text holds NUL")));
}

#[test]
fn a_pod_without_containers_is_checked_too() {
    assert_eq!(
        sightings(&[pod("uid\0", vec![])]),
        Err(Invalid("a text holds NUL"))
    );
    assert_eq!(
        pod_uids(&["uid".to_owned(), "a\0b".to_owned()]),
        Err(Invalid("a text holds NUL"))
    );
    assert_eq!(sightings(&[pod("uid", vec![])]), Ok(vec![]));
}

#[test]
fn a_name_holds_253_bytes_and_an_image_4096() {
    let (fits, long) = ("n".repeat(253), "n".repeat(254));
    let named = |name: &str| {
        let mut container = container(name, "", true);
        container.image = "i".repeat(4096);
        let mut pod = pod(name, vec![container]);
        pod.namespace = name.to_owned();
        pod.workload_kind = name.to_owned();
        pod.workload_name = name.to_owned();
        pod.pod = name.to_owned();
        pod
    };
    assert_eq!(sightings(&[named(&fits)]).map(|rows| rows.len()), Ok(1));
    assert_eq!(pod_uids(std::slice::from_ref(&fits)), Ok(()));
    assert_eq!(pod_uids(std::slice::from_ref(&long)), Err(TOO_LONG));
    let fields: [fn(&mut PodContainers, String); 6] = [
        |pod, text| pod.pod_uid = text,
        |pod, text| pod.namespace = text,
        |pod, text| pod.workload_kind = text,
        |pod, text| pod.workload_name = text,
        |pod, text| pod.pod = text,
        |pod, text| pod.containers[0].name = text,
    ];
    for (index, set) in fields.iter().enumerate() {
        let mut pod = named(&fits);
        set(&mut pod, long.clone());
        assert_eq!(sightings(&[pod]), Err(TOO_LONG), "field {index}");
    }
    // A pod without containers: its own texts are bound to the statement all the same.
    assert_eq!(sightings(&[pod(&long, vec![])]), Err(TOO_LONG));
    let mut image = named(&fits);
    image.containers[0].image = "i".repeat(4097);
    assert_eq!(sightings(&[image]), Err(TOO_LONG));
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
    // Well-formed cursors that only the filter of `decode` refuses.
    let key = |text: &str, id: i64| After {
        namespace: "shop".to_owned(),
        pod: text.to_owned(),
        container: "app".to_owned(),
        id,
    };
    for (what, bad) in [("NUL", key("web\0", 7)), ("id 0", key("web-0", 0))] {
        let cursor = encode(&bad).unwrap_or_default();
        assert!(!cursor.is_empty(), "{what}");
        assert_eq!(decode(&cursor), None, "{what}");
    }
}
