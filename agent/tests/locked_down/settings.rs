//! AC 1, AC 2: a transport that is not `auto`, `grpc` or `long-poll`, or a CA bundle that cannot be
//! used, refuses the start with an error that names the setting.

use std::time::Duration;

use crate::{ADDRESS, CA_FILE, TRANSPORT, TestResult, agent::Agent, kube::Kube};

#[tokio::test]
async fn settings_refuse_an_unreadable_bundle_and_a_bad_transport() -> TestResult {
    let kube = Kube::start(&[]).await?;
    let folder =
        std::env::temp_dir().join(format!("armoury-agent-settings-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let (missing, empty, words) = (
        folder.join("missing.pem"),
        folder.join("empty.pem"),
        folder.join("words.pem"),
    );
    std::fs::write(&empty, "")?;
    std::fs::write(&words, "not a certificate\n")?;
    // A PEM block that is no certificate (base64 of "not a certificate"), and one that is no base64.
    let (other, broken) = (folder.join("other.pem"), folder.join("broken.pem"));
    let block =
        |body: &str| format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n");
    std::fs::write(&other, block("bm90IGEgY2VydGlmaWNhdGU="))?;
    std::fs::write(&broken, block("!!!!"))?;
    let path = |file: &std::path::Path| file.display().to_string();
    let cases = [
        ("an unknown transport", TRANSPORT, "websocket".to_owned()),
        (
            "the API's word for long-poll",
            TRANSPORT,
            "long_poll".to_owned(),
        ),
        ("a bundle file that is not there", CA_FILE, path(&missing)),
        ("an empty bundle", CA_FILE, path(&empty)),
        ("a bundle without a certificate", CA_FILE, path(&words)),
        ("a PEM block that is no certificate", CA_FILE, path(&other)),
        ("a PEM block that is no base64", CA_FILE, path(&broken)),
    ];
    for (what, variable, value) in &cases {
        let settings = [(ADDRESS, "localhost:9"), (*variable, value.as_str())];
        let mut agent = Agent::start(&kube, &settings)?;
        let exited = agent.exits_within(Duration::from_secs(10)).await?;
        let status = exited
            .ok_or_else(|| format!("{what}: the agent still runs after 10 s:\n{}", agent.log()))?;
        assert!(!status.success(), "{what}: exit 0");
        let log = agent.log();
        assert!(
            log.contains(variable),
            "{what}: the error does not name {variable}:\n{log}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}
