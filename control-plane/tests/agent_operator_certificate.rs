//! Story 3.4 operator certificate (`test-db` step, served binary; AC 2, DW-115): with a TLS pair from
//! files the agent port presents the operator's chain, client certificates still come from the
//! built-in CA only, and an unreadable or invalid pair refuses the start.

use std::time::Duration;

use crate::blackbox::{
    Settings, TestResult,
    agent_identity::{AgentKey, Certificate, spki_sha256},
    agent_operator::{CERT_FILE, KEY_FILE, Operator, pem},
    agent_port::{Answer, Trust},
    clusters::Plane,
    running::{deployment_pod, eventually, heartbeat, snapshot},
    tls_capture::presented_chain,
};
use serde_json::Value;
use sqlx::PgPool;

/// The host that agents dial; the operator's certificate names it, not `agents.armoury.internal`.
const HOST: &str = "agents.corp.example";
const BUILT_IN_NAME: &str = "agents.armoury.internal";

fn first(name: &str) -> Value {
    snapshot(&[deployment_pod(name, "registry.example/web:1", name)])
}

#[sqlx::test(migrations = false)]
async fn the_port_presents_the_operator_chain_and_admits_built_in_clients(
    superuser: PgPool,
) -> TestResult {
    let operator = Operator::new(HOST)?;
    let files = operator.env();
    let env = [
        (files[0].0, files[0].1.as_str()),
        (files[1].0, files[1].1.as_str()),
    ];
    let plane = Plane::start(&superuser, "operator-cert", &env).await?;
    let (server, admin) = (&plane.server, &plane.admin);

    // The whole chain of the file, leaf first, and nothing of the built-in CA.
    let presented = presented_chain(plane.port.addr).await?;
    assert!(
        presented == [operator.leaf_der.clone(), operator.intermediate_der.clone()],
        "the port presents {} certificates, not the operator's leaf and intermediate:\n{}",
        presented.len(),
        server.log()
    );

    // An agent with the operator's root as its CA bundle verifies the chain and the dialled host,
    // and enrols. Its client certificate comes from the built-in CA, which the token names.
    let created = server.create_cluster(admin, "prod-eu-west")?;
    let trust = Trust {
        ca_der: operator.root_der.clone(),
        server_name: HOST.to_owned(),
    };
    let key = AgentKey::generate()?;
    let answer = plane
        .port
        .enrol(&trust, &created.token.text, &key.csr()?)
        .await?;
    let identity = answer
        .identity()
        .map_err(|error| format!("{error}\n{}", server.log()))?;
    assert_eq!(
        spki_sha256(&identity.ca_der)?,
        created.token.ca_fingerprint,
        "the returned CA is the built-in CA of the token"
    );
    assert!(![&operator.root_der, &operator.intermediate_der].contains(&&identity.ca_der));
    let (cluster, _) = Certificate::read(&identity.certificate_der)?.cluster()?;
    assert_eq!(cluster, created.id);

    // That certificate is admitted for renewal and for both report transports.
    let certificate = Some((identity.certificate_der.as_slice(), &key));
    let renewed = plane
        .port
        .renew(&trust, certificate, &AgentKey::generate()?.csr()?)
        .await?;
    assert!(matches!(renewed, Answer::Issued(_)), "renewal: {renewed:?}");
    let agent = plane.server.cluster(admin, &created.id)?;
    assert_eq!(agent["state"], "enrolled");
    let poller = plane.port.poller(&trust, certificate)?;
    let session = poller.send("", &first("polled")).await?.session()?;
    assert_eq!(
        poller.send(&session, &heartbeat()).await?.session()?,
        session
    );
    let stream = plane.port.open_reports(&trust, certificate)?;
    stream.send(&first("streamed")).await?;
    let rows = eventually("the gRPC snapshot", async || {
        let rows = server.running(admin, &created.id, None)?.rows;
        Ok((rows.len() == 1 && rows[0]["pod"] == "streamed").then_some(rows))
    })
    .await?;
    assert_eq!(rows.len(), 1);
    let ended = stream.finish().await?;
    assert!(ended.is_ok(), "{ended:?}");

    // A client certificate from the operator's CA is no agent identity, whatever cluster it names.
    let (_, generation) = Certificate::read(&identity.certificate_der)?.cluster()?;
    let name = format!("urn:armoury:cluster:{}:{generation}", created.id);
    let (corporate_der, corporate_key) = operator.client(&name)?;
    let corporate = Some((corporate_der.as_slice(), &corporate_key));
    let answer = plane
        .port
        .renew(&trust, corporate, &AgentKey::generate()?.csr()?)
        .await?;
    assert!(
        answer.is_refusal(),
        "renewal with an operator certificate: {answer:?}"
    );
    let answer = plane
        .port
        .poller(&trust, corporate)?
        .send("", &first("intruder"))
        .await?;
    assert!(
        answer.is_refusal(),
        "a report with an operator certificate: {answer:?}"
    );
    let stream = plane.port.open_reports(&trust, corporate)?;
    stream.send(&first("intruder")).await?;
    let ended = stream.ended().await?;
    assert!(ended.is_refusal(), "{ended:?}");
    let rows = server.running(admin, &created.id, None)?.rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["pod"], "streamed", "no refused report is stored");

    // The built-in chain is no longer presented: an agent without the bundle does not trust the port.
    let built_in = Trust {
        ca_der: identity.ca_der.clone(),
        server_name: BUILT_IN_NAME.to_owned(),
    };
    let answer = plane
        .port
        .renew(&built_in, certificate, &AgentKey::generate()?.csr()?)
        .await?;
    assert!(matches!(answer, Answer::Closed(_)), "{answer:?}");
    Ok(())
}

#[test]
fn an_invalid_pair_refuses_the_start() -> TestResult {
    let operator = Operator::new(HOST)?;
    let other = Operator::new(HOST)?;
    let folder = operator.cert_file.parent().ok_or("a folder")?;
    let missing = folder.join("missing.pem").display().to_string();
    let not_pem = folder.join("not-a-certificate.pem");
    std::fs::write(&not_pem, "not a certificate\n")?;
    let key_as_certificate = folder.join("key-as-certificate.pem");
    std::fs::write(&key_as_certificate, pem("PRIVATE KEY", &[0x30, 0x00]))?;
    let path = |file: &std::path::Path| Some(file.display().to_string());
    let (certificate, key) = (path(&operator.cert_file), path(&operator.key_file));

    // Each case with the variables that its error may name.
    let cases = [
        ("no key file", certificate.clone(), None, vec![KEY_FILE]),
        ("no certificate file", None, key.clone(), vec![CERT_FILE]),
        (
            "an unreadable certificate file",
            Some(missing.clone()),
            key.clone(),
            vec![CERT_FILE],
        ),
        (
            "an unreadable key file",
            certificate.clone(),
            Some(missing),
            vec![KEY_FILE],
        ),
        (
            "a certificate file without a certificate",
            path(&not_pem),
            key.clone(),
            vec![CERT_FILE],
        ),
        (
            "a certificate file that holds a key",
            path(&key_as_certificate),
            key,
            vec![CERT_FILE],
        ),
        (
            "the key of another certificate",
            certificate,
            path(&other.key_file),
            vec![CERT_FILE, KEY_FILE],
        ),
    ];
    for (what, certificate, key, named) in cases {
        let mut settings = Settings::without_database("http://127.0.0.1:9")?;
        settings.serve_env = vec![(CERT_FILE, certificate), (KEY_FILE, key)];
        let finished = settings.serve_to_exit(Duration::from_secs(30))?;
        assert_ne!(finished.code, Some(0), "{what}");
        assert!(
            named.iter().any(|name| finished.output.contains(name)),
            "{what}: the error names none of {named:?}:\n{}",
            finished.output
        );
        // The key itself is never printed.
        assert!(!finished.output.contains("PRIVATE KEY"), "{what}");
    }
    Ok(())
}
