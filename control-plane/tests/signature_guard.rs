//! Story 4.10 (AC 4; DW-185) the proxy guard of a real check (`test-db` step, served binary, the
//! registry stub, a held cosign): while cosign runs, its proxy refuses Sigstore and the hosts of the
//! trusted root and tunnels any other host, such as a registry's blob host.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use sqlx::PgPool;

use crate::blackbox::{
    TestResult, becomes_true,
    bundle::Workspace,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        TRUSTED_ROOT, artifact_of,
        fleet::Fleet,
        key_signer,
        signer::{Form, Signer},
        watch::WatchedCosign,
    },
};

/// The built-in root with its Rekor on a private host, which the guard must refuse too.
const PRIVATE_REKOR: &str = "rekor.corp.example";

/// The status line of the proxy's answer to `CONNECT authority`.
fn connect(proxy: &str, authority: &str) -> TestResult<String> {
    let address = proxy
        .strip_prefix("http://")
        .ok_or("not an http proxy URL")?;
    let mut stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(
        stream,
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
    )?;
    let mut answer = Vec::new();
    let mut byte = [0_u8; 1];
    while !answer.ends_with(b"\r\n") && stream.read(&mut byte)? == 1 {
        answer.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&answer).trim().to_owned())
}

#[sqlx::test(migrations = false)]
async fn the_proxy_of_a_check_refuses_sigstore_and_tunnels_other_hosts(
    superuser: PgPool,
) -> TestResult {
    let root = include_str!("../src/inventory/signatures/assets/trusted_root.json").replace(
        "https://rekor.sigstore.dev",
        &format!("https://{PRIVATE_REKOR}"),
    );
    let work = Workspace::create("sigguard")?;
    let cosign = WatchedCosign::create(&work)?;
    let env = vec![cosign.env(), (TRUSTED_ROOT, Some(root))];
    let fleet = Fleet::start(&superuser, "sigguard", Auth::Anonymous, env).await?;
    let signer = Signer::generate("guard")?;
    let image = Image::alpine("guard");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        None,
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;

    // The call's environment is written before the hold, so its proxy is the live guard.
    cosign.hold(true)?;
    let key = key_signer(&signer.public_pem()?);
    fleet
        .server
        .set_policy(&fleet.admin, std::slice::from_ref(&key))?;
    let called = becomes_true(Duration::from_secs(120), || {
        Ok(!cosign.verifications()?.is_empty())
    })?;
    assert!(called, "no cosign verify call:\n{}", fleet.server.log());
    let calls = cosign.verifications()?;
    let proxy = calls[0].variable("HTTPS_PROXY").ok_or("no HTTPS_PROXY")?;
    assert_eq!(calls[0].variable("HTTP_PROXY"), Some(proxy));
    for refused in [
        "tuf-repo-cdn.sigstore.dev:443",
        "fulcio.sigstore.dev:443",
        &format!("{PRIVATE_REKOR}:443"),
    ] {
        let answer = connect(proxy, refused)?;
        assert!(answer.starts_with("HTTP/1.1 403"), "{refused}: {answer}");
    }
    let registry = fleet.registry.authority();
    let answer = connect(proxy, &registry)?;
    assert!(answer.starts_with("HTTP/1.1 200"), "{registry}: {answer}");

    // The check itself still verifies through it.
    cosign.hold(false)?;
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;
    Ok(())
}
