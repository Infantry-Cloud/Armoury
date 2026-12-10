//! AC 2: with `agent.proxy.url` every call to the agent port tunnels through that proxy with `CONNECT`
//! and Basic proxy authentication; without it the agent dials directly and ignores the environment's
//! proxy variables.

use std::sync::Arc;

use agent_proto::v1::report::Kind;
use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{
    ADDRESS, PROXY_URL, TOKEN, TestResult,
    agent::Agent,
    kube::{Kube, pod},
    or_log,
    pki::Ca,
    port::{Event, Options, Port},
    proxy::{Asked, Proxy},
};

fn enrolment(event: &Event) -> Option<String> {
    match event {
        Event::Enrolled { token } => Some(token.clone()),
        _ => None,
    }
}

#[tokio::test]
async fn every_call_goes_through_the_proxy_with_basic_auth() -> TestResult {
    let agents = Arc::new(Ca::new("Armoury agent CA")?);
    let kube = Kube::start(&[pod("web")]).await?;
    let mut port = Port::start(Options::built_in(&agents)?).await?;
    let proxy = Proxy::start(port.addr).await?;
    // A name that only the proxy resolves, so no direct connection can reach the port.
    let address = "agents.armoury.test:8443";
    let proxy_url = format!("http://scanner:s3cr3t@{}", proxy.addr);
    let token = agents.token();
    let settings = [(ADDRESS, address), (TOKEN, &token), (PROXY_URL, &proxy_url)];
    let agent = Agent::start(&kube, &settings)?;

    let sent = port.next("the enrolment through the proxy", enrolment);
    assert_eq!(or_log(sent.await, &agent)?, token);
    let first = or_log(port.report("the snapshot through the proxy").await, &agent)?;
    assert!(matches!(first.kind, Kind::Snapshot(_)), "{first:?}");
    let seen = &port.history;
    assert!(
        seen.iter().any(Event::offers_h2),
        "the gRPC try reached the port through the proxy too: {seen:?}"
    );

    // Enrolment, the gRPC try and the long-poll session: each one a tunnel with the credentials.
    let tunnel = Asked {
        method: "CONNECT".to_owned(),
        target: address.to_owned(),
        authorization: Some(format!("Basic {}", STANDARD.encode("scanner:s3cr3t"))),
    };
    let asked = proxy.asked();
    assert!(asked.len() >= 3, "three tunnels or more: {asked:?}");
    for request in &asked {
        assert_eq!(request, &tunnel);
    }
    Ok(())
}

#[tokio::test]
async fn without_a_proxy_value_the_environment_proxy_is_ignored() -> TestResult {
    let agents = Arc::new(Ca::new("Armoury agent CA")?);
    let kube = Kube::start(&[pod("web")]).await?;
    let mut port = Port::start(Options::built_in(&agents)?).await?;
    // This proxy would tunnel to the port, so the agent works either way; only the record differs.
    let proxy = Proxy::start(port.addr).await?;
    let ambient = format!("http://{}", proxy.addr);
    let address = format!("localhost:{}", port.addr.port());
    let token = agents.token();
    let mut settings = vec![(ADDRESS, address.as_str()), (TOKEN, token.as_str())];
    // NOTE: not HTTPS_PROXY: the kube client reads it from a kubeconfig (never in a cluster) and
    // refuses the start. reqwest takes ALL_PROXY for an https URL in the same way.
    for name in ["ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"] {
        settings.push((name, &ambient));
    }
    let agent = Agent::start(&kube, &settings)?;

    let sent = port.next("the direct enrolment", enrolment);
    assert_eq!(or_log(sent.await, &agent)?, token);
    assert_eq!(proxy.asked(), [], "enrolment ignores ALL_PROXY");
    let first = or_log(port.report("the direct snapshot").await, &agent)?;
    assert!(matches!(first.kind, Kind::Snapshot(_)), "{first:?}");
    assert_eq!(proxy.asked(), [], "no call uses the environment's proxy");
    Ok(())
}
