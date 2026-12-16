//! The checkpoint interval and the strict reading of a statement and its payload.

use super::{
    statement::{Head, Sealed, Statement},
    *,
};

const TIME: &str = "2026-12-13T10:11:12.123456Z";
const ID: &str = "0190abcd-0000-7000-8000-000000000001";

fn statement() -> Statement {
    let head = Head {
        hash: "ab".repeat(32),
        id: ID.to_owned(),
        seq: 3,
    };
    Statement::new(
        head,
        TIME.to_owned(),
        TIME.to_owned(),
        TIME.to_owned(),
        "sha256:00".to_owned(),
    )
}

#[test]
fn the_interval_is_daily_unless_set_and_never_zero() {
    assert_eq!(interval(None).unwrap(), DEFAULT_INTERVAL);
    assert_eq!(DEFAULT_INTERVAL, Duration::from_secs(86_400));
    assert_eq!(interval(Some("3s")).unwrap(), Duration::from_secs(3));
    for refused in ["0s", "24", "daily", ""] {
        let error = interval(Some(refused)).unwrap_err();
        assert!(error.contains(INTERVAL_SETTING), "{refused}: {error}");
    }
}

#[test]
fn the_first_wait_is_the_time_left_and_never_more_than_one_interval() {
    let hour = Duration::from_secs(3600);
    assert_eq!(wait_until_due(Some(-5.0), hour), Duration::ZERO, "overdue");
    assert_eq!(wait_until_due(None, hour), Duration::ZERO, "no time");
    assert_eq!(
        wait_until_due(Some(90.0), hour),
        Duration::from_secs(90),
        "not yet due"
    );
    assert_eq!(
        wait_until_due(Some(86_400.0), hour),
        hour,
        "made_at in the future"
    );
}

#[test]
fn a_statement_is_compact_json_in_key_order_with_the_fields_of_version_1() {
    let text = statement().text().unwrap();
    assert_eq!(
        text,
        format!(
            r#"{{"entries":3,"format":"armoury-ledger-checkpoint","from":"{TIME}","head":{{"hash":"{}","id":"{ID}","seq":3}},"key_fingerprint":"sha256:00","made_at":"{TIME}","to":"{TIME}","version":1}}"#,
            "ab".repeat(32)
        )
    );
    assert_eq!(Statement::parse(&text), Some(statement()));
    assert_eq!(
        statement().outside_keys(),
        (
            format!("ledger/checkpoints/{TIME}.json"),
            format!("ledger/checkpoints/{TIME}.json.sigstore.json")
        )
    );
}

#[test]
fn a_statement_that_is_not_exactly_version_1_is_refused() {
    let text = statement().text().unwrap();
    let cases = [
        text.replacen('{', "{\"extra\":1,", 1),
        text.replace(":3,", ": 3,"),
        text.replace("\"version\":1", "\"version\":2"),
        text.replace("armoury-ledger-checkpoint", "other"),
        text.replacen("\"entries\":3", "\"entries\":4", 1),
        text.replace(&"ab".repeat(32), &"AB".repeat(32)),
        text.replace(ID, "not-a-uuid"),
        // UUIDs that parse but are not in the canonical lower-case, hyphenated text.
        text.replace(ID, &ID.to_uppercase()),
        text.replace(ID, &ID.replace('-', "")),
        text.replace(ID, &format!("{{{ID}}}")),
        text.replace(ID, &format!("urn:uuid:{ID}")),
        text.replacen(TIME, "2026-12-13", 1),
        format!("{text}\n"),
    ];
    for case in cases {
        assert_eq!(Statement::parse(&case), None, "{case}");
    }
    for id in [
        ID.to_uppercase(),
        ID.replace('-', ""),
        format!("{{{ID}}}"),
        format!("urn:uuid:{ID}"),
    ] {
        assert!(
            uuid::Uuid::parse_str(&id).is_ok(),
            "{id} must parse, so only the text check refuses it"
        );
    }
}

#[test]
fn a_payload_holds_exactly_the_statement_and_the_signature() {
    let good = r#"{"statement":"s","signature":"t"}"#;
    assert!(Sealed::parse(Some(good)).is_some());
    for bad in [
        "{}",
        r#"{"statement":"s"}"#,
        r#"{"statement":"s","signature":"t","note":"x"}"#,
        r#"{"statement":1,"signature":"t"}"#,
    ] {
        assert!(Sealed::parse(Some(bad)).is_none(), "{bad}");
    }
    assert!(Sealed::parse(None).is_none());
}

#[test]
fn the_last_failure_is_kept_until_a_success() {
    let failure = LastFailure::default();
    assert!(failure.get().is_none());
    failure.set(Some(Failure {
        at: jiff::Timestamp::UNIX_EPOCH,
        reason: "cosign refused".to_owned(),
    }));
    assert_eq!(
        failure.get().map(|failure| failure.reason),
        Some("cosign refused".to_owned())
    );
    failure.set(None);
    assert!(failure.get().is_none());
}
