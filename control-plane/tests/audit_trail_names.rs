//! Story 5.5 (`test-db` step, served binary): what the audit trail says about an entry: its subject, its
//! actor and its versions, from given contents and from entries that the API's own writes record.

use serde_json::{Value, json};
use sqlx::{PgPool, query};

use crate::blackbox::{
    TestResult,
    clusters::Plane,
    connections::{CONNECTIONS, basic, body},
    evidence::{Entry, append},
    findings::{checked, get, grype_db, served},
    posture::connection,
    registry_stub::{Auth, RegistryStub},
    secret,
};

const ENTRIES: &str = "/api/v1/evidence/entries";

/// The listed entry `id`: the server also appends in the background, so it is not always the newest.
fn listed_entry(list: &Value, id: &str) -> TestResult<Value> {
    let mut items = list["items"].as_array().into_iter().flatten();
    let found = items.find(|entry| entry["id"] == id);
    Ok(found.ok_or_else(|| format!("no {id} in {list}"))?.clone())
}

const A: &str = "00000000-0000-7000-8000-00000000000a";
const CVE: &str = "CVE-2021-44228";

#[sqlx::test(migrations = false)]
async fn an_entry_names_its_subject_its_actor_and_its_versions(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "trailnames").await?;
    let mut sql = store.sql().await?;
    let db = grype_db(&mut sql).await?;
    connection(&mut sql, A, "https://registry-a.example", "status = 'ok'").await?;
    checked(&mut sql, &db, &[(1, A, false)]).await?;
    query("UPDATE inventory.artifacts SET repository = 'acme/api', version = '3.4.1'")
        .execute(&mut sql)
        .await?;
    let cluster = "00000000-0000-7000-8000-0000000000c1";
    query(
        "INSERT INTO agentgw.clusters (id, name, created_by) VALUES ($1::uuid, 'prod-eu', 'test')",
    )
    .bind(cluster)
    .execute(&mut sql)
    .await?;

    let artifact = "artifact:00000000-0000-7000-8000-000000000001";
    let gone = "artifact:00000000-0000-7000-8000-000000000099";
    let cluster = format!("cluster:{cluster}");
    let removed = json!({"repository": "acme/old", "version": "1.0"});
    let package = json!({"type": "npm", "name": "lib", "version": "2"});
    let decision = json!({"vulnerability_id": CVE, "package": package, "status": "accepted",
        "justification": "tested", "user_name": "ada"});
    let policy = json!({"version": 3, "changed_by": "eve"});
    // (type, subject, content, actor) and the name, the actor in words.
    let cases = [
        (
            "scan.completed",
            artifact,
            json!({"finding_count": 3}),
            "system:scan",
            Some("acme/api 3.4.1"),
            "armoury",
        ),
        (
            "artifact.removed",
            gone,
            removed,
            "armoury",
            Some("acme/old 1.0"),
            "armoury",
        ),
        (
            "scan.completed",
            gone,
            json!({}),
            "armoury",
            None,
            "armoury",
        ),
        (
            "cluster.enrolled",
            &cluster,
            json!({}),
            "agent:7",
            Some("prod-eu"),
            "armoury-agent",
        ),
        (
            "cluster.revoked",
            "cluster:x",
            json!({"name": "old"}),
            "user:u1",
            Some("old"),
            "u1",
        ),
        (
            "connection.deleted",
            "connection:1",
            json!({"url": "https://gone.example"}),
            "user:u1",
            Some("https://gone.example"),
            "u1",
        ),
        (
            "triage.decision_recorded",
            "finding:0f",
            decision,
            "user:u1",
            Some("lib 2 · CVE-2021-44228"),
            "ada",
        ),
        (
            "triage.vendor_vex_imported",
            "vex_document:1",
            json!({"vendor": "Acme Security", "version": 2, "user_name": "ada"}),
            "user:u1",
            Some("Acme Security"),
            "ada",
        ),
        (
            "signature.policy.changed",
            "signature-policy",
            policy,
            "user:u1",
            None,
            "eve",
        ),
        (
            "enrichment.kev.activated",
            "enrichment_snapshot:4",
            json!({"version": "2026.12.24"}),
            "armoury",
            Some("2026.12.24"),
            "armoury",
        ),
        (
            "fixture.fact",
            "größe:✓",
            json!("text"),
            "armoury",
            None,
            "armoury",
        ),
    ];
    let mut read = Vec::new();
    for (entry_type, subject, payload, actor, name, words) in cases {
        let entry = Entry {
            entry_type,
            actor,
            tool_versions: json!({"grype": "0.122.1"}),
            ..Entry::fact(subject, payload)
        };
        let id = append(&mut sql, &entry).await?.to_string();
        let listed = listed_entry(&get(&server, ENTRIES, &auditor)?, &id)?;
        assert_eq!(listed["entry_type"], entry_type);
        assert_eq!(listed["subject"], subject);
        assert_eq!(listed["subject_name"].as_str(), name, "{listed}");
        assert_eq!(listed["actor"], words, "{listed}");
        assert_eq!(listed["tool_versions"], json!({"grype": "0.122.1"}));
        let detail = get(&server, &format!("{ENTRIES}/{id}"), &auditor)?;
        assert_eq!(detail["entry"], listed, "the list and the entry agree");
        read.push(listed);
    }
    assert_eq!(read[0]["finding_count"], 3);
    assert_eq!(
        read[6]["decision"],
        json!({"status": "accepted", "reason": "tested"})
    );
    assert_eq!(read[7]["subject_kind"], "vendor_vex");
    assert_eq!(read[8].get("feed_version"), None, "a policy is no feed");
    assert_eq!(read[9]["feed_version"], "2026.12.24");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn what_a_person_does_has_their_name_and_the_name_of_the_subject(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "trailperson", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let password = secret();
    let registry = RegistryStub::start(Auth::Basic, "reader", &password)?;
    let input = body(
        &registry.url(),
        "basic",
        "catalog",
        &[],
        basic("reader", &password),
    );
    let id = server.create_connection(admin, &input)?;
    server.wait_for_status(admin, &id, "ok")?;
    let path = format!("{CONNECTIONS}/{id}");
    let changed = server.json_call(admin, "PUT", &path, &input)?;
    assert_eq!(changed.status, 200, "{}", changed.body);
    let deleted = server.json_call(admin, "DELETE", &path, &Value::Null)?;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    let cluster = server.create_cluster(admin, "prod-eu-west")?;
    let revoked = server.revoke_cluster(admin, &cluster.id)?;
    assert_eq!(revoked.status, 200, "{}", revoked.body);

    for (kind, name, expected) in [
        (
            "connection",
            // As the URL is stored.
            format!("{}/", registry.url()),
            ["deleted", "updated", "created"].as_slice(),
        ),
        (
            "cluster",
            "prod-eu-west".to_owned(),
            &["revoked", "enrollment_created"],
        ),
    ] {
        let list = get(server, &format!("{ENTRIES}?subject_kind={kind}"), admin)?;
        let read: Vec<_> = list["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| ["entry_type", "actor", "subject_name"].map(|field| item[field].clone()))
            .collect();
        let expected: Vec<_> = expected
            .iter()
            .map(|what| {
                [
                    json!(format!("{kind}.{what}")),
                    json!("admin-user"),
                    json!(name),
                ]
            })
            .collect();
        assert_eq!(read, expected, "{list}");
    }
    Ok(())
}
