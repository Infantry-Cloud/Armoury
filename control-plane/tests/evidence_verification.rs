//! Story 2.1 verification tests (`test-db` step; AC 7): `GET /api/v1/evidence/verification` recomputes
//! the chain in the control plane and reports `intact`, or the first entry that a tamperer changed.

use crate::blackbox::{
    Server, TestResult,
    checkpoints::started,
    database::Store,
    evidence::{
        Entry, LEDGER, append, clear_of_month_change, drop_months, month_start, odd_partitions,
        set_clock,
    },
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_scalar, raw_sql};

const VERIFICATION: &str = "/api/v1/evidence/verification";
const ENTRIES: i64 = 6;
/// The ID of a forged entry.
const FORGED: &str = "'0190aaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee'::uuid";

/// The verification report, read with a session cookie.
fn verify(server: &Server, cookie: &str) -> TestResult<Value> {
    let response = server.with_session("GET", VERIFICATION, cookie)?;
    assert_eq!(response.status, 200, "{}", response.body);
    response.json()
}

/// Six entries with every kind of content: facts, digests, tool versions and a correction.
async fn seed(app: &mut PgConnection) -> TestResult {
    let digest = format!("sha256:{}", "cd".repeat(32));
    let versions = json!({"syft": "1.19.0", "grype": "0.87.0", "grype_db": "2026-12-01T08:00:00Z"});
    let connection = json!({"id": 1, "name": "registry", "endpoint": "https://registry.example"});
    let decision = json!({
        "decision": "not_affected",
        "note": "größe ✓ \"quoted\" \\ line\nbreak",
        "score": 7.5,
        "count": 12_345_678_901_234_567_890_u64,
        "nested": {"b": [1, 2, {"a": null}], "a": true},
    });
    let scan = |subject| Entry {
        entry_type: "scan.completed",
        payload: None,
        payload_digest: Some(digest.as_str()),
        tool_versions: versions.clone(),
        actor: "system:scan",
        ..Entry::fact(subject, json!(null))
    };
    let triage = |payload| Entry {
        entry_type: "triage.decision",
        actor: "user:analyst",
        ..Entry::fact(
            "finding:CVE-2026-0003@pkg:golang/example.com/mod@v1.2.3",
            payload,
        )
    };

    append(app, &Entry::fact("connection:1", connection)).await?;
    append(app, &scan("artifact:registry.example/app@sha256:1234")).await?;
    let original = append(app, &triage(decision)).await?;
    append(app, &Entry::fact("größe:✓", json!({}))).await?;
    append(app, &scan("artifact:registry.example/other@sha256:5678")).await?;
    let correction = Entry {
        supersedes: Some(original),
        ..triage(json!({"decision": "affected"}))
    };
    append(app, &correction).await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn intact_chain_reports_intact(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "intact").await?;
    let server = store.settings.serve()?;
    server
        .get(VERIFICATION)?
        .assert_unauthenticated("no session")?;
    // The auditor is the lowest role: every role may verify.
    let auditor = store.session_for("auditor").await?;

    // Story 4.11: the start appends the signing key entry and the first checkpoint.
    let base = started(&store, &server).await?;
    let empty = verify(&server, &auditor)?;
    assert_eq!(empty["status"], "intact", "a new ledger: {empty}");
    assert_eq!(empty["entries"], base, "{empty}");
    assert!(empty["first_broken"].is_null(), "{empty}");

    seed(&mut store.database.application().await?).await?;
    // One more entry in the partition of the next month: the chain crosses partitions.
    let mut sql = store.sql().await?;
    let next_month = month_start(&mut sql, 1).await?;
    set_clock(&mut sql, &next_month, "1 day").await?;
    append(&mut sql, &Entry::fact("month:next", json!({"n": 7}))).await?;
    let partitions: i64 = query_scalar("SELECT count(DISTINCT tableoid) FROM evidence.ledger")
        .fetch_one(&mut sql)
        .await?;
    assert_eq!(partitions, 2, "the entries are in two month partitions");

    let report = verify(&server, &auditor)?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["entries"], base + ENTRIES + 1, "{report}");
    assert!(report["first_broken"].is_null(), "{report}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn sessions_in_another_time_zone_keep_utc_hashes_and_months(superuser: PgPool) -> TestResult {
    clear_of_month_change(&superuser).await?;
    let store = Store::create(&superuser, "zone").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let base = started(&store, &server).await?;
    // The control plane's sessions are UTC, but an administrator's may not be (13 hours ahead here).
    let zone = "SET TIME ZONE 'Pacific/Auckland'";
    let mut app = store.database.application().await?;
    query(zone).execute(&mut app).await?;
    seed(&mut app).await?;
    let report = verify(&server, &auditor)?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["entries"], base + ENTRIES, "{report}");

    let mut sql = store.sql().await?;
    let dropped = drop_months(&mut sql, LEDGER, 1).await?;
    assert!(
        dropped.len() >= 3,
        "armoury migrate makes three months ahead; dropped {dropped:?}"
    );
    let mut owner = store.database.owner().await?;
    query(zone).execute(&mut owner).await?;
    let created: i32 = query_scalar("SELECT evidence.ensure_partitions(3)")
        .fetch_one(&mut owner)
        .await?;
    assert!(
        usize::try_from(created)? >= dropped.len(),
        "created {created}"
    );
    assert_eq!(
        odd_partitions(&mut sql, LEDGER).await?,
        Vec::<String>::new(),
        "every new partition is one calendar month (UTC)"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn superuser_tamper_reports_the_first_broken_entry(superuser: PgPool) -> TestResult {
    let store = Store::create(&superuser, "tamper").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    // The seeded entries follow the start entries (Story 4.11): `at` gives their `seq`.
    let base = started(&store, &server).await?;
    let at = |n: i64| n + base;
    seed(&mut store.database.application().await?).await?;

    // The tamperer has every right: a superuser session that also skips triggers.
    let mut sql = store.sql().await?;
    raw_sql(
        "SET session_replication_role = replica; \
         CREATE TABLE public.ledger_copy AS TABLE evidence.ledger;",
    )
    .execute(&mut sql)
    .await?;
    assert_eq!(verify(&server, &auditor)?["status"], "intact");

    // (the change, its statement, the `seq` of the first entry that no longer verifies)
    let cases = [
        (
            "the payload of a fact",
            format!(
                "UPDATE evidence.ledger SET payload = jsonb_set(payload, '{{decision}}', '\"affected\"') WHERE seq = {}",
                at(3)
            ),
            at(3),
        ),
        (
            "the subject",
            format!(
                "UPDATE evidence.ledger SET subject = subject || 'x' WHERE seq = {}",
                at(2)
            ),
            at(2),
        ),
        (
            "the entry type",
            format!(
                "UPDATE evidence.ledger SET entry_type = 'scan.completed' WHERE seq = {}",
                at(3)
            ),
            at(3),
        ),
        (
            "the actor",
            format!(
                "UPDATE evidence.ledger SET actor = 'user:mallory' WHERE seq = {}",
                at(4)
            ),
            at(4),
        ),
        (
            "the tool versions",
            format!(
                "UPDATE evidence.ledger SET tool_versions = '{{\"grype\": \"0.0.1\"}}' WHERE seq = {}",
                at(2)
            ),
            at(2),
        ),
        (
            "the payload digest",
            format!(
                "UPDATE evidence.ledger SET payload_digest = 'sha256:' || repeat('0', 64) WHERE seq = {}",
                at(5)
            ),
            at(5),
        ),
        (
            "the entry time",
            format!(
                "UPDATE evidence.ledger SET recorded_at = recorded_at - interval '1 millisecond' WHERE seq = {}",
                at(5)
            ),
            at(5),
        ),
        (
            "the superseded entry",
            format!(
                "UPDATE evidence.ledger SET supersedes = NULL WHERE seq = {}",
                at(6)
            ),
            at(6),
        ),
        (
            "the entry ID",
            format!(
                "UPDATE evidence.ledger SET id = {FORGED} WHERE seq = {}",
                at(3)
            ),
            at(3),
        ),
        (
            "the stored hash",
            format!(
                "UPDATE evidence.ledger SET hash = sha256('forged') WHERE seq = {}",
                at(4)
            ),
            at(4),
        ),
        (
            "the previous hash",
            format!(
                "UPDATE evidence.ledger SET prev_hash = sha256('forged') WHERE seq = {}",
                at(5)
            ),
            at(5),
        ),
        (
            "a removed entry",
            format!("DELETE FROM evidence.ledger WHERE seq = {}", at(3)),
            at(4),
        ),
        (
            "two entries",
            format!(
                "UPDATE evidence.ledger SET actor = 'user:mallory' WHERE seq IN ({}, {})",
                at(2),
                at(5)
            ),
            at(2),
        ),
        (
            "the first entry",
            "UPDATE evidence.ledger SET subject = 'connection:2' WHERE seq = 1".to_owned(),
            1,
        ),
        (
            "the last entry",
            format!(
                "UPDATE evidence.ledger SET payload = '{{\"decision\": \"fixed\"}}' WHERE seq = {}",
                at(6)
            ),
            at(6),
        ),
    ];
    for (what, statement, seq) in cases {
        let changed = query(AssertSqlSafe(statement))
            .execute(&mut sql)
            .await?
            .rows_affected();
        assert!(changed > 0, "{what}: the statement changes the ledger");
        let id: String = query_scalar("SELECT id::text FROM evidence.ledger WHERE seq = $1")
            .bind(seq)
            .fetch_one(&mut sql)
            .await?;

        let report = verify(&server, &auditor)?;
        assert_eq!(report["status"], "broken", "{what}: {report}");
        let broken = &report["first_broken"];
        assert_eq!(broken["seq"], seq, "{what}: {report}");
        assert_eq!(broken["id"], id.as_str(), "{what}: {report}");
        assert!(
            broken["reason"]
                .as_str()
                .is_some_and(|reason| !reason.is_empty()),
            "{what}: the report gives a reason: {report}"
        );

        // Each case starts from the ledger as it was appended, which verifies again.
        raw_sql(
            "DELETE FROM evidence.ledger; \
             INSERT INTO evidence.ledger SELECT * FROM public.ledger_copy;",
        )
        .execute(&mut sql)
        .await?;
        let restored = verify(&server, &auditor)?;
        assert_eq!(restored["status"], "intact", "{what}, restored: {restored}");
        assert_eq!(
            restored["entries"],
            base + ENTRIES,
            "{what}, restored: {restored}"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it(
    superuser: PgPool,
) -> TestResult {
    let store = Store::create(&superuser, "pages").await?;
    let server = store.settings.serve()?;
    let auditor = store.session_for("auditor").await?;
    let base = started(&store, &server).await?;
    let mut sql = store.sql().await?;
    // The control plane reads 1,000 entries a page: this chain spans two pages. Every second
    // entry has no tool versions (NULL), which `append` stores and hashes as `{}`.
    raw_sql(
        "DO $$ BEGIN FOR n IN 1..1005 LOOP PERFORM evidence.append(entry_type => 'fixture.page', \
         subject => 'entry:' || n, payload => jsonb_build_object('n', n), payload_digest => NULL, \
         tool_versions => CASE WHEN n % 2 = 0 THEN '{}'::jsonb END, actor => 'system:test'); \
         END LOOP; END $$",
    )
    .execute(&mut sql)
    .await?;
    let report = verify(&server, &auditor)?;
    assert_eq!(report["status"], "intact", "{report}");
    assert_eq!(report["entries"], base + 1005, "{report}");

    // A changed entry on the second page: a verification that stops after one page misses it.
    let tamper = |subject: &str| {
        format!(
            "SET session_replication_role = replica; \
             UPDATE evidence.ledger SET subject = '{subject}' WHERE seq = 1003"
        )
    };
    raw_sql(AssertSqlSafe(tamper("entry:forged")))
        .execute(&mut sql)
        .await?;
    let report = verify(&server, &auditor)?;
    assert_eq!(report["status"], "broken", "second page: {report}");
    assert_eq!(report["first_broken"]["seq"], 1003, "second page: {report}");
    raw_sql(AssertSqlSafe(tamper(&format!("entry:{}", 1003 - base))))
        .execute(&mut sql)
        .await?;
    let restored = verify(&server, &auditor)?;
    assert_eq!(restored["status"], "intact", "restored: {restored}");

    // A forged copy of the last entry of the first page (the key is `seq, recorded_at`), then an
    // entry before the chain: a page that starts after `seq` 1000 or at `seq` 1 reads neither.
    let copy = |seq: &str| {
        format!(
            "SET session_replication_role = replica; DELETE FROM evidence.ledger WHERE id = {FORGED}; \
             INSERT INTO evidence.ledger SELECT {seq}, {FORGED}, recorded_at + interval '1 microsecond', \
             entry_type, subject, payload, payload_digest, tool_versions, actor, supersedes, prev_hash, hash \
             FROM evidence.ledger WHERE seq = 1000"
        )
    };
    let strays = [
        ("a second seq 1000", 1000, "seq 1000 is held by 2 entries"),
        ("seq 0", 0, "seq 0 is outside the chain"),
    ];
    for (what, seq, reason) in strays {
        raw_sql(AssertSqlSafe(copy(&seq.to_string())))
            .execute(&mut sql)
            .await?;
        let report = verify(&server, &auditor)?;
        assert_eq!(report["status"], "broken", "{what}: {report}");
        assert_eq!(report["first_broken"]["seq"], seq, "{what}: {report}");
        let given = report["first_broken"]["reason"].as_str();
        assert!(
            given.is_some_and(|given| given.contains(reason)),
            "{report}"
        );
        assert_eq!(report["entries"], base + 1006, "{what}: {report}");
    }
    Ok(())
}
