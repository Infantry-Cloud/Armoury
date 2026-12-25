//! Unit tests of the audit trail: the kind and the name of a subject, the odd contents and the cursor range.

use armoury_httpapi::models::{AuditSubjectKind as Kind, ListAuditEntriesQueryParams};

use super::{After, Asked, model, names, store::Row, versions};

fn row(subject: &str) -> Row {
    Row {
        subject: subject.to_owned(),
        ..Row::default()
    }
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn a_subject_has_a_kind_and_an_odd_one_is_other() {
    for (subject, kind) in [
        ("artifact:registry.example/app@sha256:1234", Kind::Software),
        ("finding:0f", Kind::Finding),
        ("connection:1", Kind::Connection),
        ("cluster:1", Kind::Cluster),
        ("grype_db:v6", Kind::VulnerabilityData),
        ("enrichment_snapshot:4", Kind::VulnerabilityData),
        ("feed_bundle:sha256:ab", Kind::VulnerabilityData),
        ("vex_document:1", Kind::VendorVex),
        ("signature-policy", Kind::SignaturePolicy),
        ("checkpoint:2026-12-13T10:11:12.123456Z", Kind::AuditTrail),
        ("key:sha256:ab", Kind::AuditTrail),
        ("größe:✓", Kind::Other),
        ("artifacts", Kind::Other),
    ] {
        assert_eq!(names::kind(subject), kind, "{subject}");
    }
    let (known, software) = names::prefixes(Kind::Software);
    assert_eq!((known, software), (true, vec!["artifact"]));
    let (known, all) = names::prefixes(Kind::Other);
    assert_eq!((known, all.len()), (false, 11));
}

#[test]
fn a_name_comes_from_the_content_else_the_id_alone_stays() {
    let known = names::Known::default();
    let finding = Row {
        package_name: some("log4j-core"),
        package_version: some("2.17.0"),
        vulnerability_id: some("CVE-2021-44228"),
        ..row("finding:0f")
    };
    let removed = Row {
        repository: some("acme/api"),
        version: some("1.2"),
        ..row("artifact:00000000-0000-7000-8000-000000000001")
    };
    let snapshot = Row {
        version: some("2026.12.24"),
        ..row("enrichment_snapshot:4")
    };
    for (row, name) in [
        (finding, some("log4j-core 2.17.0 · CVE-2021-44228")),
        (removed, some("acme/api 1.2")),
        (snapshot, some("2026.12.24")),
        (row("grype_db:v6.1.10"), some("v6.1.10")),
        (row("feed_bundle:sha256:ab"), some("sha256:ab")),
        (row("artifact:registry.example/app@sha256:1234"), None),
        (row("connection:1"), None),
        (row("signature-policy"), None),
        (row("key:"), None),
        (row("größe:✓"), None),
    ] {
        assert_eq!(names::name(&row, &known), name, "{}", row.subject);
    }
}

#[test]
fn an_odd_content_leaves_the_entry_readable() {
    let decision = |status: &str| Row {
        entry_type: "triage.decision_recorded".to_owned(),
        status: some(status),
        justification: some("tested"),
        ..row("finding:0f")
    };
    let known = names::Known::default();
    let read = model(decision("accepted"), &known).unwrap();
    assert_eq!(read.decision.unwrap().reason, some("tested"));
    assert_eq!(model(decision("odd"), &known).unwrap().decision, None);
    let scan = Row {
        entry_type: "scan.completed".to_owned(),
        finding_count: some("1e400"),
        ..row("artifact:1")
    };
    assert_eq!(model(scan, &known).unwrap().finding_count, None);
    assert!(versions("[1]").is_empty());
    let read = versions(r#"{"osv": null, "syft": "1.57.2", "n": 2}"#);
    assert_eq!(read.len(), 2);
    assert_eq!((&*read["syft"], &*read["n"]), ("1.57.2", "2"));
}

#[test]
fn a_time_outside_the_ledger_is_refused_or_held_to_the_epoch() {
    let after = |recorded_us| After {
        seq: 1,
        recorded_us,
    };
    assert!(after(0).in_range() && after(1_797_000_000_000_000).in_range());
    for forged in [-1, i64::MIN, i64::MAX] {
        assert!(!after(forged).in_range(), "{forged}");
    }
    let asked = |from: &str, to: &str| {
        let query = format!(r#"{{"from":"{from}","to":"{to}"}}"#);
        let query: ListAuditEntriesQueryParams = serde_json::from_str(&query).unwrap();
        Asked::checked(&query).map(|asked| (asked.filters.from_us, asked.filters.to_us))
    };
    let oldest = "-009999-01-02T01:59:59Z";
    assert_eq!(
        asked(oldest, "1970-01-01T00:00:01Z"),
        Ok((Some(0), Some(1_000_000)))
    );
    assert_eq!(asked(oldest, oldest), Ok((Some(0), Some(0))));
    assert!(asked("2026-12-25T00:00:00Z", "2026-12-24T00:00:00Z").is_err());
}
