//! AC 2 (DW-115): with a CA bundle the agent verifies the port's chain against the bundle and the
//! dialled host name, and takes an identity only when its CA has the token's fingerprint.

use std::{path::PathBuf, sync::Arc};

use agent_proto::v1::report::Kind;

use crate::{
    ADDRESS, CA_FILE, TOKEN, TestResult,
    agent::Agent,
    kube::{Kube, pod},
    or_log,
    pki::{Ca, pem},
    port::{Event, Options, Port},
};

/// A port behind an operator's certificate, and an agent that dials it as `localhost` with the
/// operator's root as its bundle.
struct Operated {
    kube: Kube,
    port: Port,
    agent: Agent,
    token: String,
    bundle: PathBuf,
}

impl Drop for Operated {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.bundle);
    }
}

/// `certified` is the host that the operator's certificate names; `returned_ca` is what enrolment
/// returns instead of the built-in CA.
async fn operated(certified: &str, returned_ca: Option<Vec<u8>>) -> TestResult<Operated> {
    let agents = Arc::new(Ca::new("Armoury agent CA")?);
    let root = Ca::new("Operator root CA")?;
    let issuing = root.issuing("Operator issuing CA")?;
    let kube = Kube::start(&[pod("web")]).await?;
    let options = Options {
        server: issuing.leaf(certified)?,
        intermediates: vec![issuing.der.clone()],
        returned_ca,
        ..Options::built_in(&agents)?
    };
    let port = Port::start(options).await?;
    let bundle = std::env::temp_dir().join(format!("armoury-agent-ca-{}.pem", port.addr.port()));
    std::fs::write(&bundle, pem(&root.der))?;
    let address = format!("localhost:{}", port.addr.port());
    let token = agents.token();
    let file = bundle.display().to_string();
    let settings = [
        (ADDRESS, address.as_str()),
        (TOKEN, &token),
        (CA_FILE, &file),
    ];
    let agent = Agent::start(&kube, &settings)?;
    Ok(Operated {
        kube,
        port,
        agent,
        token,
        bundle,
    })
}

fn enrolment(event: &Event) -> Option<String> {
    match event {
        Event::Enrolled { token } => Some(token.clone()),
        _ => None,
    }
}

/// True when the agent sent its token to the port.
fn token_sent(port: &mut Port) -> bool {
    let enrolled = |event: &Event| matches!(event, Event::Enrolled { .. });
    port.drain().iter().any(enrolled)
}

#[tokio::test]
async fn a_bundle_trusts_the_operator_chain_for_the_dialled_host() -> TestResult {
    let mut network = operated("localhost", None).await?;
    let sent = network.port.next("the enrolment", enrolment);
    assert_eq!(or_log(sent.await, &network.agent)?, network.token);
    // The agent stores the issued identity and reports with it, over the operator's chain.
    let stored = or_log(network.kube.identity_stored().await, &network.agent)?;
    let first = network.port.report("the snapshot");
    let first = or_log(first.await, &network.agent)?;
    assert!(matches!(first.kind, Kind::Snapshot(_)), "{first:?}");
    assert!(
        first.certificate_der == stored,
        "the report presents the stored certificate"
    );
    Ok(())
}

#[tokio::test]
async fn a_bundle_with_another_host_is_a_wrong_server() -> TestResult {
    // The control: the same bundle and chain enrol when the certificate names the dialled host.
    let mut right = operated("localhost", None).await?;
    let sent = right.port.next("the control enrolment", enrolment);
    or_log(sent.await, &right.agent)?;
    drop(right);

    // A certificate of the same CA for another host: the agent ends the handshake and gives up.
    let mut wrong = operated("agents.corp.example", None).await?;
    let hello = |event: &Event| matches!(event, Event::Hello { .. }).then_some(());
    let dialled = wrong.port.next("the agent's ClientHello", hello);
    or_log(dialled.await, &wrong.agent)?;
    let error = wrong.agent.logged_error().await?;
    assert!(error.contains("the token is not sent"), "{error}");
    assert!(!token_sent(&mut wrong.port), "the token is not sent");
    assert_eq!(wrong.kube.patches(), 0, "no identity is stored");
    Ok(())
}

#[tokio::test]
async fn enrol_refuses_a_ca_without_the_token_fingerprint() -> TestResult {
    // The control: the built-in CA of the token is taken and stored.
    let mut honest = operated("localhost", None).await?;
    let sent = honest.port.next("the control enrolment", enrolment);
    or_log(sent.await, &honest.agent)?;
    or_log(honest.kube.identity_stored().await, &honest.agent)?;
    drop(honest);

    // A server that the bundle trusts returns another CA: the bundle does not replace the token's
    // fingerprint, so the agent takes no identity from it.
    let other = Ca::new("Another agent CA")?;
    let mut lying = operated("localhost", Some(other.der.clone())).await?;
    let sent = lying.port.next("the enrolment", enrolment);
    or_log(sent.await, &lying.agent)?;
    // The log says that this server has the token, so the admin knows to issue a new one.
    let error = lying.agent.logged_error().await?;
    assert!(error.contains("the token was sent"), "{error}");
    assert_eq!(lying.kube.patches(), 0, "no identity is stored");
    let reported = |event: &Event| matches!(event, Event::Report(_));
    let seen = lying.port.drain();
    assert!(!seen.iter().any(reported), "no report: {seen:?}");
    Ok(())
}
