//! Story 4.10 (AC 3, AC 4; NFR4, ARCH19) what cosign gets and where it goes (`test-db` step, served
//! binary, the registry stub, a watched real cosign): the registry password only in a per-call
//! Docker config, and no call beyond the registry for a key or a keyless signer.

use std::{
    io::{Read, Write},
    net::TcpStream,
    path::Path,
    process::Command,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use sqlx::PgPool;

use crate::blackbox::{
    TestResult, assert_log_holds_none, becomes_true,
    bundle::{Workspace, cosign as real_cosign},
    evidence_search::tables_holding,
    registry_image::Image,
    registry_stub::Auth,
    signatures::{
        artifact_of,
        fleet::{Fleet, READER},
        key_signer,
        keyless::{self, Podinfo},
        keyless_signer,
        signer::{Form, Signer},
        watch::{Call, Recorder, WatchedCosign},
    },
};

/// Everything that a cosign call may get from the control plane.
const ALLOWED: [&str; 6] = [
    "DOCKER_CONFIG",
    "HOME",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "TMPDIR",
];

/// True when a call's proxy guard still answers on `port`: only the guard refuses a Sigstore host
/// with 403. A listener of another test on the same freed port is no guard.
fn guard_answers(port: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect(format!("127.0.0.1:{port}")) else {
        return false;
    };
    let request =
        b"CONNECT fulcio.sigstore.dev:443 HTTP/1.1\r\nHost: fulcio.sigstore.dev:443\r\n\r\n";
    let mut answer = [0_u8; 12];
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .is_ok()
        && stream.write_all(request).is_ok()
        && stream.read_exact(&mut answer).is_ok()
        && &answer == b"HTTP/1.1 403"
}

/// The calls that verified `digest`; an error when there is none.
fn calls_for(cosign: &WatchedCosign, digest: &str) -> TestResult<Vec<Call>> {
    let mut calls = cosign.verifications()?;
    calls.retain(|call| {
        call.arguments
            .iter()
            .any(|argument| argument.ends_with(digest))
    });
    if calls.is_empty() {
        return Err(format!("no cosign verify call for {digest}").into());
    }
    Ok(calls)
}

#[sqlx::test(migrations = false)]
async fn the_registry_password_reaches_cosign_only_in_its_docker_config(
    superuser: PgPool,
) -> TestResult {
    let work = Workspace::create("sigcredentials")?;
    let cosign = WatchedCosign::create(&work)?;
    let fleet = Fleet::start(
        &superuser,
        "sigcredentials",
        Auth::Basic,
        vec![cosign.env()],
    )
    .await?;
    let signer = Signer::generate("credentials")?;
    let image = Image::alpine("credentials");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        fleet.credentials(),
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    fleet
        .server
        .set_policy(&fleet.admin, &[key_signer(&signer.public_pem()?)])?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;
    let artifact = artifact_of(&mut sql, &image.digest).await?;
    // The registry refuses a call without the password, so `verified` shows that cosign had it.
    fleet
        .server
        .checked_under(&fleet.auditor, &artifact, "verified", 1)?;

    let (authority, password) = (fleet.registry.authority(), fleet.password.as_str());
    let basic = STANDARD.encode(format!("{READER}:{password}"));
    let reference = format!("{authority}/team/app@{}", image.digest);
    for call in calls_for(&cosign, &image.digest)? {
        // AC 3: never argv. The reference is the digest, never a tag.
        assert_eq!(
            call.arguments.last(),
            Some(&reference),
            "{:?}",
            call.arguments
        );
        for argument in &call.arguments {
            assert!(
                !argument.contains(password) && !argument.contains(&basic),
                "the password is in argv"
            );
            assert!(
                !argument.starts_with("--registry-"),
                "{argument}: credentials belong in the Docker config"
            );
        }
        // The environment names the run folder and the proxy guard, and holds no secret.
        let names: Vec<&str> = call.environment.keys().map(String::as_str).collect();
        assert_eq!(names, ALLOWED, "{:?}", call.environment);
        for value in call.environment.values() {
            assert!(
                !value.contains(password) && !value.contains(&basic),
                "the password is in the environment"
            );
        }
        let folder = call.variable("DOCKER_CONFIG").ok_or("no DOCKER_CONFIG")?;
        assert_eq!(call.variable("HOME"), Some(folder));
        assert_eq!(call.variable("TMPDIR"), Some(folder));
        let folder = Path::new(folder);
        let own = folder.starts_with(&fleet.server.temp) && folder != fleet.server.temp;
        assert!(own, "{} is the call's own folder", folder.display());
        // 0700 and 0600; `get(..10)` drops the attribute mark that some systems add (`@`, `.`).
        let modes: Vec<_> = call.modes.iter().map(|mode| mode.get(..10)).collect();
        assert_eq!(modes, [Some("drwx------"), Some("-rw-------")]);
        // The password is in the Docker config of that call, for this registry only.
        let config: Value =
            serde_json::from_str(call.docker_config.as_deref().ok_or("no Docker config")?)?;
        let auths = config["auths"].as_object().ok_or("no auths")?;
        assert_eq!(auths.keys().collect::<Vec<_>>(), [&authority], "{config}");
        assert_eq!(config["auths"][&authority]["auth"], basic.as_str());
        // The folder, with the Docker config, is gone after the call.
        let removed = becomes_true(Duration::from_secs(30), || Ok(!folder.exists()))?;
        assert!(removed, "{} outlived its call", folder.display());
    }
    assert_eq!(
        tables_holding(&mut sql, &[password, &basic]).await?,
        Vec::new()
    );
    assert_log_holds_none(&fleet.server, &[password, &basic], "a signature check");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn cosign_reaches_only_the_registry(superuser: PgPool) -> TestResult {
    let work = Workspace::create("sigegress")?;
    let cosign = WatchedCosign::create(&work)?;
    // Every call that cosign sends to a proxy reaches this recorder, in place of the proxy guard.
    let recorder = Recorder::start()?;
    cosign.through(&recorder.url())?;
    let fleet = Fleet::start_in(
        &superuser,
        "sigegress",
        Auth::Bearer,
        vec![cosign.env()],
        true,
    )
    .await?;
    let signer = Signer::generate("egress")?;
    let image = Image::alpine("egress");
    fleet.registry.image("team/app", "1", &image);
    signer.sign(
        &fleet.registry,
        fleet.credentials(),
        "team/app",
        &image.digest,
        Form::Bundle,
    )?;
    let podinfo = Podinfo::load()?;
    podinfo.serve(&fleet.registry);
    let signers = [
        key_signer(&signer.public_pem()?),
        keyless_signer(keyless::ISSUER, keyless::SUBJECT),
    ];
    fleet.server.set_policy(&fleet.admin, &signers)?;
    fleet.connect()?;
    let mut sql = fleet.store.sql().await?;

    // AC 4, air-gapped: a key signature and a keyless signature both verify.
    let keyed = artifact_of(&mut sql, &image.digest).await?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &keyed, "verified", 1)?;
    assert_eq!(seen["signer"], signer.fingerprint()?.as_str(), "{seen}");
    let keyless_image = artifact_of(&mut sql, &podinfo.image.digest).await?;
    let seen = fleet
        .server
        .checked_under(&fleet.auditor, &keyless_image, "verified", 1)?;
    assert_eq!(
        seen["signer"],
        format!("{} ({})", keyless::SUBJECT, keyless::ISSUER).as_str(),
        "{seen}"
    );

    // No call left for a proxy: nothing went to Fulcio, Rekor, the TUF repository or another host.
    assert_eq!(recorder.requests(), Vec::<String>::new());
    let authority = fleet.registry.authority();
    let mut calls = calls_for(&cosign, &image.digest)?;
    calls.extend(calls_for(&cosign, &podinfo.image.digest)?);
    let mut identities = 0;
    for call in &calls {
        // The trusted root is a file of the call, so cosign never reads the TUF repository.
        let root = call
            .flag("--trusted-root")
            .ok_or("a verify call without --trusted-root")?;
        assert!(!root.is_empty(), "{:?}", call.arguments);
        // The proxy guard (DW-185): a loopback proxy of this call only, refusing Sigstore; gone after it.
        for name in ["HTTPS_PROXY", "HTTP_PROXY"] {
            let proxy = call.variable(name).ok_or("no proxy guard")?;
            let port = proxy
                .strip_prefix("http://127.0.0.1:")
                .ok_or_else(|| format!("{name}={proxy} is not a loopback port"))?;
            assert!(!guard_answers(port), "{name}={proxy} outlived its call");
        }
        assert_eq!(call.variable("NO_PROXY"), Some(authority.as_str()));
        // Exact identities only (O6).
        for argument in &call.arguments {
            assert!(!argument.contains("-regexp"), "{argument}");
        }
        if call.flag("--certificate-identity").is_some() {
            assert_eq!(call.flag("--certificate-identity"), Some(keyless::SUBJECT));
            assert_eq!(
                call.flag("--certificate-oidc-issuer"),
                Some(keyless::ISSUER)
            );
            identities += 1;
        }
    }
    assert!(identities >= 1, "the keyless signer was checked: {calls:?}");

    // The control: the same cosign without a trusted root file asks the proxy for the TUF repository.
    let reference = format!(
        "{authority}/{}@{}",
        keyless::REPOSITORY,
        podinfo.image.digest
    );
    let home = work.folder("control-home")?;
    let status = Command::new(real_cosign()?)
        .env_clear()
        .env("HOME", &home)
        .env("HTTPS_PROXY", recorder.url())
        .env("HTTP_PROXY", recorder.url())
        .current_dir(&home)
        .args([
            "verify",
            "--allow-http-registry",
            "--registry-token",
            crate::blackbox::registry_stub::TOKEN,
        ])
        .args([
            "--certificate-identity",
            keyless::SUBJECT,
            "--certificate-oidc-issuer",
            keyless::ISSUER,
        ])
        .arg(&reference)
        .output()?
        .status;
    assert!(
        !status.success(),
        "cosign verified without a trusted root and without Sigstore"
    );
    let asked = recorder.requests();
    assert!(
        asked
            .iter()
            .any(|line| line.starts_with("CONNECT tuf-repo-cdn.sigstore.dev:443")),
        "{asked:?}"
    );
    Ok(())
}
