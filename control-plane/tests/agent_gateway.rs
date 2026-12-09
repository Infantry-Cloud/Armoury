//! Story 3.1 agent port tests (`test-db` step, `rustls` client; AC 2, AC 4): TLS ends at the port, only
//! enrolment needs no client certificate, bad certificates are refused, and the CA outlives a restart.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use crate::blackbox::{
    TestResult,
    agent_identity::{AgentKey, foreign_identity},
    agent_port::{Answer, CERTIFICATE_LIFETIME, ENROLL, LISTEN_ADDR, TOKEN_LIFETIME},
    clusters::{CLUSTERS, Plane, ledger_types},
    s3_stub::S3Stub,
    secret,
};
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn enrolment_is_the_only_call_without_a_client_certificate(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "nocert", &[]).await?;
    let created = plane.server.create_cluster(&plane.admin, "edge")?;
    let trust = plane.port.trust(&created.token.ca_fingerprint).await?;
    // NOTE: `agent/src/identity/client.rs` SERVER_NAME verifies this name; change both together.
    assert_eq!(trust.server_name, "agents.armoury.internal");
    let key = AgentKey::generate()?;

    // A renewal without a client certificate is refused on that route.
    let answer = plane.port.renew(&trust, None, &key.csr()?).await?;
    let Answer::Refused { status, code } = &answer else {
        return Err(format!("a renewal without a certificate: {answer:?}").into());
    };
    assert_eq!(*status, 401, "{answer:?}");
    assert!(code.ends_with("CERTIFICATE_REQUIRED"), "{answer:?}");
    // Enrolment is reached without one: the answer is about the token.
    let answer = plane
        .port
        .enrol(&trust, &created.token.unknown(), &key.csr()?)
        .await?;
    answer.assert_code("TOKEN_INVALID", "enrolment without a certificate");

    // The agent port serves agents only, and the REST port serves no agent call.
    let cookie = format!("{}={}", crate::blackbox::auth::COOKIE, plane.admin);
    assert_eq!(plane.port.get_status(&trust, CLUSTERS, &cookie).await?, 404);
    let response = plane.server.send(
        "POST",
        ENROLL,
        &[("Content-Type", "application/x-protobuf")],
        "",
    )?;
    // NOTE: 405 comes from the web app fallback, which serves `GET` only.
    assert!(
        matches!(response.status, 404 | 405),
        "{}: {}",
        response.status,
        response.body
    );

    // The port speaks TLS only: plain HTTP gets no HTTP answer.
    let mut plain = TcpStream::connect_timeout(&plane.port.addr, Duration::from_secs(5))?;
    plain.set_read_timeout(Some(Duration::from_secs(10)))?;
    plain.write_all(
        b"GET /api/v1/healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )?;
    let mut reply = Vec::new();
    // A reset is also "no answer"; the bytes read so far decide.
    let _ = plain.read_to_end(&mut reply);
    assert!(
        !reply.starts_with(b"HTTP/"),
        "{:?}",
        String::from_utf8_lossy(&reply)
    );

    // The token is still unused after all of this.
    plane.enrol(&created).await?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_revoked_or_invalid_client_certificate_is_refused(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "refuse", &[]).await?;
    let first = plane.enrolled("payments").await?;
    let csr = AgentKey::generate()?.csr()?;
    let renew = |identity| plane.port.renew(&first.trust, identity, &csr);
    // Control: the certificate is admitted before each refusal below.
    renew(first.identity()).await?.identity()?;

    // A certificate with the same cluster name from another CA.
    let (foreign_der, foreign_key) = foreign_identity(&first.certificate.uris[0])?;
    let answer = renew(Some((&foreign_der, &foreign_key))).await?;
    assert!(
        answer.is_refusal(),
        "a certificate of another CA: {answer:?}"
    );
    renew(first.identity()).await?.identity()?;

    // A new enrolment of the same cluster ends every earlier certificate at once.
    let second = plane
        .enrol(&plane.server.new_token(&plane.admin, &first.id)?)
        .await?;
    let (cluster, generation) = second.certificate.cluster()?;
    assert_eq!(cluster, first.id, "the cluster keeps its ID");
    assert!(
        generation > first.certificate.cluster()?.1,
        "the generation rises"
    );
    // The handshake check ends it before any route can answer.
    let answer = renew(first.identity()).await?;
    assert!(
        matches!(answer, Answer::Closed(_)),
        "a certificate of an earlier generation: {answer:?}"
    );
    // A connection held open across the revocation gets the refusal on its next request.
    let open = plane.port.connection(&first.trust, second.identity())?;
    plane
        .port
        .renew_on(&open, &first.trust, &csr)
        .await?
        .identity()?;

    // A revocation refuses the next connection of the current certificate.
    let response = plane.server.revoke_cluster(&plane.admin, &first.id)?;
    assert_eq!(response.status, 200, "{}", response.body);
    let answer = plane.port.renew_on(&open, &first.trust, &csr).await?;
    answer.assert_code(
        "CERTIFICATE_REFUSED",
        "the open connection of a revoked cluster",
    );
    // A new connection ends at the handshake check, before any route answers.
    for (what, identity) in [
        ("current", second.identity()),
        ("earlier", first.identity()),
    ] {
        let answer = renew(identity).await?;
        assert!(
            matches!(answer, Answer::Closed(_)),
            "the {what} certificate of a revoked cluster: {answer:?}"
        );
    }

    // No refused call issued a certificate: the ledger holds the three renewals of the controls.
    let mut sql = plane.store.sql().await?;
    let entries = ledger_types(&mut sql, &first.id).await?;
    let renewals = entries
        .iter()
        .filter(|entry| *entry == "cluster.certificate_renewed")
        .count();
    assert_eq!(renewals, 3, "{entries:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn the_ca_survives_a_restart_and_a_master_key_rotation(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "castore", &[]).await?;
    let agent = plane.enrolled("long-lived").await?;
    let csr = AgentKey::generate()?.csr()?;
    let first_key = plane.store.settings.master_key.clone();
    let mut sql = plane.store.sql().await?;
    let first_key_id: String = sqlx::query_scalar("SELECT key_id FROM agentgw.authority")
        .fetch_one(&mut sql)
        .await?;
    drop(sql);

    // A restart keeps the CA: the agent's trust and its certificate still work.
    let plane = plane.restart(|_| {})?;
    plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?
        .identity()?;

    // A rotation re-wraps the CA key: after it, the previous master key is not needed.
    let second_key = format!("{}{}", secret(), secret());
    let plane = plane.restart(|store| {
        store.settings.master_key.clone_from(&second_key);
        store
            .settings
            .serve_env
            .push(("ARMOURY_PREVIOUS_MASTER_KEY", Some(first_key)));
    })?;
    plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?
        .identity()?;
    // The re-wrap runs in its own task: wait until it moved the CA key, as `keyring_rotation.rs` does.
    let mut sql = plane.store.sql().await?;
    let mut moved = false;
    for _ in 0..120 {
        let key_ids: Vec<String> = sqlx::query_scalar("SELECT key_id FROM agentgw.authority")
            .fetch_all(&mut sql)
            .await?;
        moved = key_ids.len() == 1 && key_ids[0] != first_key_id;
        if moved {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(moved, "the CA key moves to the new master key");
    drop(sql);
    let plane = plane.restart(|store| {
        store
            .settings
            .serve_env
            .retain(|(name, _)| *name != "ARMOURY_PREVIOUS_MASTER_KEY");
    })?;
    plane
        .port
        .renew(&agent.trust, agent.identity(), &csr)
        .await?
        .identity()?;
    // The same CA signs for a new cluster.
    let other = plane.enrolled("after-rotation").await?;
    assert_eq!(other.trust.ca_der, agent.trust.ca_der);
    Ok(())
}

#[test]
fn a_lifetime_outside_its_range_refuses_the_start() -> TestResult {
    let object_store = S3Stub::start(true)?;
    // Certificates: 1 hour to 90 days. Tokens: more than zero, at most 24 hours.
    for (name, value) in [
        (CERTIFICATE_LIFETIME, "59m"),
        (CERTIFICATE_LIFETIME, "2161h"),
        (CERTIFICATE_LIFETIME, "soon"),
        (TOKEN_LIFETIME, "0s"),
        (TOKEN_LIFETIME, "25h"),
        (LISTEN_ADDR, "not-an-address"),
    ] {
        let mut settings = crate::blackbox::Settings::without_database(&object_store.endpoint())?;
        settings.serve_env.push((name, Some(value.to_owned())));
        let run = settings.serve_to_exit(Duration::from_secs(20))?;
        assert_ne!(run.code, Some(0), "{name}={value}:\n{}", run.output);
        assert!(
            run.output.contains(name),
            "{name}={value}: the message names the variable:\n{}",
            run.output
        );
    }
    // A taken agent port refuses the start too, so the control plane never runs without it.
    let taken = std::net::TcpListener::bind("127.0.0.1:0")?;
    let mut settings = crate::blackbox::Settings::without_database(&object_store.endpoint())?;
    let addr = taken.local_addr()?.to_string();
    settings.serve_env.push((LISTEN_ADDR, Some(addr.clone())));
    let run = settings.serve_to_exit(Duration::from_secs(20))?;
    assert_ne!(run.code, Some(0), "a taken agent port:\n{}", run.output);
    assert!(
        run.output
            .contains(&format!("binding the agent port {addr}")),
        "the message names the agent port:\n{}",
        run.output
    );
    Ok(())
}
