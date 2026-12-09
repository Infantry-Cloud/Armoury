//! Story 3.1 cluster tests (`test-db` step, served binary; AC 3, AC 5, AC 6): the token shows one time and
//! only its hash is stored, a revoked cluster is refused and stays, and each event has one ledger entry.

use crate::blackbox::{
    TestResult,
    agent_identity::AgentKey,
    agent_port::Answer,
    assert_log_holds_none,
    clusters::{CLUSTERS, Plane, ledger_types, tables_holding},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query_scalar};

/// Cluster entries under any subject but the one cluster's: a stray entry hides from `ledger_types`.
const ELSEWHERE: &str = "SELECT count(*) FROM evidence.ledger \
     WHERE entry_type LIKE 'cluster.%' AND subject <> 'cluster:' || $1";

async fn count(sql: &mut PgConnection, statement: &str, id: &str) -> TestResult<i64> {
    Ok(query_scalar(sqlx::AssertSqlSafe(statement.to_owned()))
        .bind(id)
        .fetch_one(sql)
        .await?)
}

#[sqlx::test(migrations = false)]
async fn a_token_is_shown_one_time_and_only_its_hash_is_stored(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "clusters", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let created = server.create_cluster(admin, "prod-eu-west")?;
    assert_eq!(
        created.cluster["name"], "prod-eu-west",
        "{}",
        created.cluster
    );
    assert_eq!(created.cluster["state"], "pending", "{}", created.cluster);
    assert!(
        created.cluster.get("revoked_at").is_none(),
        "{}",
        created.cluster
    );
    assert_eq!(created.token.random.len(), 32, "32 random bytes");
    assert_eq!(
        created.token.ca_fingerprint.len(),
        32,
        "a SHA-256 fingerprint"
    );

    // Only an admin creates a cluster; a name is used one time and is not empty.
    for role in ["auditor", "analyst"] {
        let cookie = plane.store.session_for(role).await?;
        let response = server.json_call(&cookie, "POST", CLUSTERS, &json!({ "name": "theirs" }))?;
        assert_eq!(response.status, 403, "{role}: {}", response.body);
        let path = format!("{CLUSTERS}/{}/enrollments", created.id);
        let response = server.json_call(&cookie, "POST", &path, &Value::Null)?;
        assert_eq!(response.status, 403, "{role}: {}", response.body);
    }
    // The outer spaces go before the name is stored, so a padded name is the same name.
    let response = server.json_call(
        admin,
        "POST",
        CLUSTERS,
        &json!({ "name": " prod-eu-west " }),
    )?;
    assert_eq!(response.status, 409, "{}", response.body);
    assert_eq!(response.error()?.0, "name_in_use");
    let padded = server.create_cluster(admin, "  edge-1 ")?;
    assert_eq!(padded.cluster["name"], "edge-1", "{}", padded.cluster);
    let response = server.json_call(admin, "POST", CLUSTERS, &json!({ "name": " " }))?;
    assert_eq!(response.status, 400, "{}", response.body);
    assert_eq!(response.error()?.0, "invalid_request");
    let unknown = format!("{CLUSTERS}/00000000-0000-7000-8000-000000000000/enrollments");
    let response = server.json_call(admin, "POST", &unknown, &Value::Null)?;
    assert_eq!(response.status, 404, "{}", response.body);
    assert_eq!(response.error()?.0, "not_found");

    // Every role reads the list, and no later answer shows the token again.
    let auditor = plane.store.session_for("auditor").await?;
    let list = server.json_call(&auditor, "GET", CLUSTERS, &Value::Null)?;
    assert_eq!(list.status, 200, "{}", list.body);
    let items = list.json()?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let names: Vec<&Value> = items.iter().map(|item| &item["name"]).collect();
    assert_eq!(names, ["prod-eu-west", "edge-1"], "{}", list.body);
    assert!(
        !list.body.contains(&created.token.random_text),
        "the list shows no token"
    );

    // The database holds the SHA-256 hash of the random part, and the token nowhere.
    let mut sql = plane.store.sql().await?;
    assert_eq!(
        tables_holding(&mut sql, &created.token.hash()).await?,
        ["agentgw.enrollment_tokens"],
        "the hash of the random part"
    );
    let none = Vec::<String>::new();
    assert_eq!(
        tables_holding(&mut sql, &created.token.random_text).await?,
        none
    );
    assert_eq!(
        tables_holding(&mut sql, &hex::encode(&created.token.random)).await?,
        none
    );

    // A new token replaces the unused one: the old token gives no certificate.
    let replaced = server.new_token(admin, &created.id)?;
    assert_ne!(replaced.token.random, created.token.random);
    assert_eq!(replaced.id, created.id);
    assert_eq!(
        tables_holding(&mut sql, &created.token.hash()).await?,
        none,
        "the old hash is gone"
    );
    let trust = plane.port.trust(&created.token.ca_fingerprint).await?;
    let key = AgentKey::generate()?;
    let answer = plane
        .port
        .enrol(&trust, &created.token.text, &key.csr()?)
        .await?;
    answer.assert_code("TOKEN_INVALID", "the replaced token");
    assert_eq!(server.cluster(admin, &created.id)?["state"], "pending");
    plane.enrol(&replaced).await?;
    assert_eq!(server.cluster(admin, &created.id)?["state"], "enrolled");

    let secrets = [
        &created.token.random_text,
        &replaced.token.random_text,
        &padded.token.random_text,
    ];
    assert_log_holds_none(server, &secrets.map(String::as_str), "enrollment tokens");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revoked_cluster_is_refused_and_keeps_its_row(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "revoke", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let agent = plane.enrolled("payments").await?;
    let csr = AgentKey::generate()?.csr()?;
    plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?
        .identity()?;

    // Only an admin revokes.
    for role in ["auditor", "analyst"] {
        let cookie = plane.store.session_for(role).await?;
        let response = server.revoke_cluster(&cookie, &agent.id)?;
        assert_eq!(response.status, 403, "{role}: {}", response.body);
    }
    assert_eq!(server.cluster(admin, &agent.id)?["state"], "enrolled");
    let unknown = server.revoke_cluster(admin, "00000000-0000-7000-8000-000000000000")?;
    assert_eq!(unknown.status, 404, "{}", unknown.body);

    // A token from before the revocation must not undo it.
    let early = server.new_token(admin, &agent.id)?;
    let before = jiff::Timestamp::now().as_second();
    let response = server.revoke_cluster(admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let revoked = response.json()?;
    assert_eq!(revoked["state"], "revoked", "{revoked}");
    let at: jiff::Timestamp = revoked["revoked_at"]
        .as_str()
        .ok_or("no revoked_at")?
        .parse()?;
    assert!(
        (at.as_second() - before).abs() < 60,
        "revoked_at is the revocation time: {at}"
    );

    // The next connection is refused, and the cluster stays with its earlier states.
    let answer = plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?;
    assert!(answer.is_refusal(), "a revoked cluster: {answer:?}");
    let shown = server.cluster(admin, &agent.id)?;
    assert_eq!(
        (&shown["state"], &shown["revoked_at"]),
        (&revoked["state"], &revoked["revoked_at"])
    );
    assert_eq!(shown["name"], "payments");
    let mut sql = plane.store.sql().await?;
    let rows = "SELECT count(*) FROM agentgw.clusters WHERE id = $1::uuid";
    assert_eq!(count(&mut sql, rows, &agent.id).await?, 1, "the row stays");
    let versions = "SELECT count(*) FROM agentgw.clusters_history WHERE id = $1::uuid";
    assert!(
        count(&mut sql, versions, &agent.id).await? >= 2,
        "pending and enrolled are in history"
    );
    let key = AgentKey::generate()?;
    plane
        .port
        .enrol(&agent.trust, &early.token.text, &key.csr()?)
        .await?
        .assert_code("TOKEN_INVALID", "a token from before the revocation");

    // A second revocation keeps the first time and withdraws a token issued since.
    let late = server.new_token(admin, &agent.id)?;
    let response = server.revoke_cluster(admin, &agent.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.json()?["revoked_at"], revoked["revoked_at"]);
    plane
        .port
        .enrol(&agent.trust, &late.token.text, &key.csr()?)
        .await?
        .assert_code("TOKEN_INVALID", "a token withdrawn by a second revocation");
    assert_eq!(server.cluster(admin, &agent.id)?["state"], "revoked");

    // The admin enrols the same cluster again: it keeps its ID, and the old certificate stays refused.
    let again = plane.enrol(&server.new_token(admin, &agent.id)?).await?;
    assert_eq!(again.certificate.cluster()?.0, agent.id);
    assert!(again.certificate.cluster()?.1 > agent.certificate.cluster()?.1);
    let shown = server.cluster(admin, &agent.id)?;
    assert_eq!(shown["state"], "enrolled", "{shown}");
    assert!(shown.get("revoked_at").is_none(), "{shown}");
    plane
        .port
        .renew(&again.trust, again.identity(), &csr)
        .await?
        .identity()?;
    let answer = plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?;
    assert!(
        matches!(answer, Answer::Closed(_)),
        "the certificate from before the revocation: {answer:?}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn each_enrollment_renewal_and_revocation_has_one_entry(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "clusterlog", &[]).await?;
    let (server, admin) = (&plane.server, &plane.admin);
    let created = server.create_cluster(admin, "prod-ap-south")?;
    let mut sql = plane.store.sql().await?;
    assert_eq!(
        ledger_types(&mut sql, &created.id).await?,
        ["cluster.enrollment_created"]
    );

    let agent = plane.enrol(&created).await?;
    let next = AgentKey::generate()?;
    let renewed = plane
        .port
        .renew(&agent.trust, agent.identity(), &next.csr()?)
        .await?
        .identity()?;
    let response = server.revoke_cluster(admin, &created.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let events = [
        "cluster.enrollment_created",
        "cluster.enrolled",
        "cluster.certificate_renewed",
        "cluster.revoked",
    ];
    assert_eq!(ledger_types(&mut sql, &created.id).await?, events);
    assert_eq!(count(&mut sql, ELSEWHERE, &created.id).await?, 0);

    // Each certificate entry names the certificate by its fingerprint, and the generation.
    let renewed_sha256 = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(
        &renewed.certificate_der,
    ));
    let generation = agent.certificate.cluster()?.1.to_string();
    for (entry_type, fingerprint) in [
        ("cluster.enrolled", &agent.certificate.sha256),
        ("cluster.certificate_renewed", &renewed_sha256),
    ] {
        let payload: String = query_scalar(
            "SELECT payload::text FROM evidence.ledger WHERE subject = 'cluster:' || $1 AND entry_type = $2",
        )
        .bind(&created.id)
        .bind(entry_type)
        .fetch_one(&mut sql)
        .await?;
        assert!(
            payload.contains(fingerprint.as_str()),
            "{entry_type}: {payload}"
        );
        let payload: Value = serde_json::from_str(&payload)?;
        assert_eq!(
            payload["generation"].to_string(),
            generation,
            "{entry_type}: {payload}"
        );
    }

    // A refused call adds no entry: a used token, and a renewal after the revocation.
    let key = AgentKey::generate()?;
    let answer = plane
        .port
        .enrol(&agent.trust, &created.token.text, &key.csr()?)
        .await?;
    answer.assert_code("TOKEN_USED", "the used token");
    let answer = plane
        .port
        .renew(&agent.trust, agent.identity(), &key.csr()?)
        .await?;
    assert!(answer.is_refusal(), "{answer:?}");
    assert_eq!(ledger_types(&mut sql, &created.id).await?, events);

    // A new token is an enrollment of its own.
    server.new_token(admin, &created.id)?;
    assert_eq!(
        ledger_types(&mut sql, &created.id).await?.len(),
        events.len() + 1
    );
    assert_eq!(
        ledger_types(&mut sql, &created.id)
            .await?
            .last()
            .map(String::as_str),
        Some(events[0])
    );

    // A second revocation adds no entry.
    let entries = ledger_types(&mut sql, &created.id).await?.len();
    let response = server.revoke_cluster(admin, &created.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(ledger_types(&mut sql, &created.id).await?.len(), entries);
    assert_eq!(count(&mut sql, ELSEWHERE, &created.id).await?, 0);
    Ok(())
}
