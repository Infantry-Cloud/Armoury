//! Story 3.1 enrollment tests (`test-db` step, served binary, `rustls` client; AC 4): an agent
//! enrols with a single-use token and its own key, and renews without a token.

use std::time::Duration;

use crate::blackbox::{
    TestResult,
    agent_identity::{AgentKey, Certificate},
    agent_port::{Answer, CERTIFICATE_LIFETIME, TOKEN_LIFETIME},
    clusters::{Plane, ledger_types},
};
use sqlx::{PgPool, query_scalar};

const DAY: i64 = 24 * 60 * 60;
/// How far a certificate time may be from the expected one: the issue takes time, and a CA may
/// back-date `not_before` for clock skew.
const SLACK: i64 = 10 * 60;

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

#[sqlx::test(migrations = false)]
async fn an_agent_enrols_with_its_own_key_and_the_token_is_consumed(
    superuser: PgPool,
) -> TestResult {
    let plane = Plane::start(&superuser, "enrol", &[]).await?;
    let created = plane.server.create_cluster(&plane.admin, "prod-eu-west")?;
    // The agent checks the server against the token before it sends the token.
    let trust = plane.port.trust(&created.token.ca_fingerprint).await?;

    // The CSR asks for the name of another cluster; only its public key counts.
    let key = AgentKey::generate()?;
    let claimed = "urn:armoury:cluster:00000000-0000-7000-8000-00000000beef:9";
    let before = now();
    let answer = plane
        .port
        .enrol(&trust, &created.token.text, &key.csr_claiming(claimed)?)
        .await?;
    let identity = answer
        .identity()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;

    let certificate = Certificate::read(&identity.certificate_der)?;
    let (cluster, generation) = certificate.cluster()?;
    assert_eq!(
        cluster, created.id,
        "the certificate names the token's cluster"
    );
    assert!(generation >= 1, "the first generation is at least 1");
    assert_eq!(
        certificate.spki_der,
        key.spki_der(),
        "the certificate holds the agent's own public key"
    );
    assert!(certificate.client_auth_only, "client authentication only");
    assert!(
        !certificate.is_ca && certificate.dns.is_empty(),
        "no CA flag and no DNS name"
    );
    assert!(certificate.not_before <= now(), "valid from now");
    // 30 days is the default lifetime.
    let lifetime = certificate.not_after - before;
    assert!(
        (lifetime - 30 * DAY).abs() < SLACK,
        "the lifetime is 30 days"
    );
    assert_eq!(
        identity.not_after, certificate.not_after,
        "not_after of the answer"
    );
    assert_eq!(
        identity.ca_der, trust.ca_der,
        "the answer holds the CA that the token names"
    );
    let shown = plane.server.cluster(&plane.admin, &created.id)?;
    assert_eq!(shown["state"], "enrolled", "{shown}");

    // The token works one time: a second enrolment gives a clear code and no certificate.
    let second = AgentKey::generate()?;
    let again = plane
        .port
        .enrol(&trust, &created.token.text, &second.csr()?)
        .await?;
    again.assert_code("TOKEN_USED", "a second enrolment");

    // The certificate is valid for the server: a renewal with it passes.
    let renewed = plane
        .port
        .renew(
            &trust,
            Some((&identity.certificate_der, &key)),
            &second.csr()?,
        )
        .await?;
    renewed.identity()?;
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_reused_or_expired_token_is_refused(superuser: PgPool) -> TestResult {
    let plane = Plane::start(&superuser, "tokens", &[]).await?;
    let created = plane.server.create_cluster(&plane.admin, "one-use")?;
    // One hour is the default token lifetime.
    let lifetime = created.expires_at.as_second() - now();
    assert!(
        (lifetime - 60 * 60).abs() < 60,
        "the token lifetime is {lifetime} s"
    );
    let trust = plane.port.trust(&created.token.ca_fingerprint).await?;

    // Two enrolments at once with one token: one atomic update consumes it, so one gets a certificate.
    let (first, second) = (AgentKey::generate()?, AgentKey::generate()?);
    let (first_csr, second_csr) = (first.csr()?, second.csr()?);
    let (one, two) = tokio::join!(
        plane.port.enrol(&trust, &created.token.text, &first_csr),
        plane.port.enrol(&trust, &created.token.text, &second_csr),
    );
    let (issued, refused): (Vec<Answer>, Vec<Answer>) = [one?, two?]
        .into_iter()
        .partition(|answer| matches!(answer, Answer::Issued(_)));
    assert_eq!(
        issued.len(),
        1,
        "one enrolment wins: {issued:?} {refused:?}\n{}",
        plane.server.log()
    );
    refused[0].assert_code("TOKEN_USED", "the enrolment that lost");
    let mut sql = plane.store.sql().await?;
    let enrolled = ledger_types(&mut sql, &created.id).await?;
    assert_eq!(enrolled, ["cluster.enrollment_created", "cluster.enrolled"]);

    // An unknown token and a malformed one get the same answer, so a caller learns nothing.
    let key = AgentKey::generate()?;
    let unknown = plane
        .port
        .enrol(&trust, &created.token.unknown(), &key.csr()?)
        .await?;
    unknown.assert_code("TOKEN_INVALID", "an unknown token");
    let Answer::Refused {
        status: unknown_status,
        code: unknown_code,
    } = unknown
    else {
        return Err("assert_code admits only a refusal".into());
    };
    let no_fingerprint = format!("armoury-enroll-v1.{}", created.token.random_text);
    let other_version = created.token.text.replace("-v1.", "-v2.");
    for malformed in ["", "not-a-token", &no_fingerprint, &other_version] {
        let answer = plane.port.enrol(&trust, malformed, &key.csr()?).await?;
        let Answer::Refused { status, code } = answer else {
            return Err(format!("the token {malformed:?}: {answer:?}").into());
        };
        assert_eq!(
            (status, &code),
            (unknown_status, &unknown_code),
            "the token {malformed:?}"
        );
    }

    // A CSR that does not verify is a bad request, and the token stays usable.
    let fresh = plane.server.create_cluster(&plane.admin, "bad-csr")?;
    let answer = plane
        .port
        .enrol(&trust, &fresh.token.text, b"not a csr")
        .await?;
    answer.assert_code("REQUEST_INVALID", "a CSR that does not verify");
    assert!(
        matches!(answer, Answer::Refused { status: 400, .. }),
        "{answer:?}"
    );
    // A body above the 64 KiB limit is refused before it is read as a request.
    let oversized = vec![0_u8; 65 * 1024];
    let answer = plane
        .port
        .enrol(&trust, &fresh.token.text, &oversized)
        .await?;
    assert!(
        matches!(answer, Answer::Refused { status: 413, .. }),
        "{answer:?}"
    );
    plane
        .port
        .enrol(&trust, &fresh.token.text, &key.csr()?)
        .await?
        .identity()?;

    // An expired token gives its own code, and the cluster stays as it was.
    let plane = plane.restart(|store| {
        store
            .settings
            .serve_env
            .push((TOKEN_LIFETIME, Some("1s".to_owned())));
    })?;
    let short = plane.server.create_cluster(&plane.admin, "too-late")?;
    // The token expires on the database clock, which can run behind this host's clock.
    let started = std::time::Instant::now();
    while !query_scalar::<_, bool>("SELECT now() > $1::timestamptz")
        .bind(short.expires_at.to_string())
        .fetch_one(&mut sql)
        .await?
    {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the token expires at {}",
            short.expires_at
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let late = plane
        .port
        .enrol(&trust, &short.token.text, &key.csr()?)
        .await?;
    late.assert_code("TOKEN_EXPIRED", "an expired token");
    let shown = plane.server.cluster(&plane.admin, &short.id)?;
    assert_eq!(shown["state"], "pending", "{shown}");
    assert_eq!(
        ledger_types(&mut sql, &short.id).await?,
        ["cluster.enrollment_created"]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_certificate_renews_without_a_token(superuser: PgPool) -> TestResult {
    // One hour is the shortest lifetime that the setting admits.
    let plane = Plane::start(&superuser, "renew", &[(CERTIFICATE_LIFETIME, "1h")]).await?;
    let before = now();
    let agent = plane.enrolled("prod-us-east").await?;
    let lifetime = agent.certificate.not_after - before;
    assert!(
        (lifetime - 60 * 60).abs() < SLACK,
        "the lifetime is one hour"
    );

    // The agent makes a new key for each renewal and sends no token.
    let next = AgentKey::generate()?;
    let answer = plane
        .port
        .renew(&agent.trust, agent.identity(), &next.csr()?)
        .await?;
    let identity = answer
        .identity()
        .map_err(|error| format!("{error}\n{}", plane.server.log()))?;
    let renewed = Certificate::read(&identity.certificate_der)?;
    assert_eq!(
        renewed.cluster()?,
        agent.certificate.cluster()?,
        "the same cluster and generation"
    );
    assert_eq!(
        renewed.spki_der,
        next.spki_der(),
        "the certificate holds the new public key"
    );
    assert_ne!(renewed.sha256, agent.certificate.sha256);
    assert!(renewed.client_auth_only && !renewed.is_ca, "{renewed:?}");
    assert!(
        renewed.not_after >= agent.certificate.not_after,
        "{renewed:?}"
    );
    assert_eq!(identity.not_after, renewed.not_after);
    assert_eq!(identity.ca_der, agent.trust.ca_der);

    // The new certificate renews again, and the old one works until it expires.
    let third = AgentKey::generate()?;
    let with_new = plane
        .port
        .renew(
            &agent.trust,
            Some((&identity.certificate_der, &next)),
            &third.csr()?,
        )
        .await?;
    with_new.identity()?;
    plane
        .port
        .renew(&agent.trust, agent.identity(), &third.csr()?)
        .await?
        .identity()?;

    let shown = plane.server.cluster(&plane.admin, &agent.id)?;
    assert_eq!(shown["state"], "enrolled", "{shown}");
    let mut sql = plane.store.sql().await?;
    let renewals = ledger_types(&mut sql, &agent.id).await?;
    let count = renewals
        .iter()
        .filter(|entry| *entry == "cluster.certificate_renewed")
        .count();
    assert_eq!(count, 3, "{renewals:?}");
    Ok(())
}
