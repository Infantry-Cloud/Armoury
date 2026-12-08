//! Unit tests of the SBOM job: Syft's call, its output, redaction, the worker count, the Syft
//! timeout setting and the pins.

use std::path::Path;

use oci_client::secrets::RegistryAuth;

use super::{syft::syft_call, *};
use crate::inventory::registry::PullAccess;

const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// A credential made at run time, so no password is a literal in the source (CodeQL).
fn secret() -> String {
    format!("s3cr3t-{}", Uuid::now_v7().simple())
}

fn access(auth: RegistryAuth, http: bool) -> PullAccess {
    PullAccess {
        authority: "registry.example:5000".to_owned(),
        http,
        auth,
    }
}

fn value<'a>(env: &'a [(String, String)], name: &str) -> Option<&'a str> {
    env.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn syft_gets_credentials_in_env_never_in_argv() {
    let password = secret();
    let workdir = Path::new("/tmp/armoury-syft-run");
    let basic = access(
        RegistryAuth::Basic("reader".to_owned(), password.clone()),
        false,
    );
    let (args, env) = syft_call(
        &basic,
        "team/app",
        DIGEST,
        Some("linux/amd64"),
        None,
        workdir,
    );
    assert_eq!(
        args,
        [
            format!("registry:registry.example:5000/team/app@{DIGEST}").as_str(),
            "-o",
            "syft-json",
            "--platform",
            "linux/amd64"
        ]
    );
    assert!(!args.iter().any(|arg| arg.contains(&password)));
    let names: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "HOME",
            "TMPDIR",
            "SYFT_CHECK_FOR_APP_UPDATE",
            "SYFT_REGISTRY_AUTH_AUTHORITY",
            "SYFT_REGISTRY_AUTH_USERNAME",
            "SYFT_REGISTRY_AUTH_PASSWORD"
        ],
        "nothing else, so no host configuration or proxy reaches Syft"
    );
    assert_eq!(value(&env, "HOME"), Some("/tmp/armoury-syft-run"));
    assert_eq!(value(&env, "TMPDIR"), Some("/tmp/armoury-syft-run"));
    assert_eq!(value(&env, "SYFT_CHECK_FOR_APP_UPDATE"), Some("false"));
    assert_eq!(
        value(&env, "SYFT_REGISTRY_AUTH_AUTHORITY"),
        Some("registry.example:5000")
    );
    assert_eq!(
        value(&env, "SYFT_REGISTRY_AUTH_PASSWORD"),
        Some(password.as_str())
    );

    let token = secret();
    let (args, env) = syft_call(
        &access(RegistryAuth::Bearer(token.clone()), true),
        "a",
        DIGEST,
        None,
        None,
        workdir,
    );
    assert!(!args.iter().any(|arg| arg.contains(&token)));
    assert_eq!(args.len(), 3, "a single image gets no --platform: {args:?}");
    assert_eq!(
        value(&env, "SYFT_REGISTRY_AUTH_TOKEN"),
        Some(token.as_str())
    );
    assert_eq!(value(&env, "SYFT_REGISTRY_INSECURE_USE_HTTP"), Some("true"));
    assert_eq!(value(&env, "SYFT_REGISTRY_AUTH_USERNAME"), None);

    let (_, env) = syft_call(
        &access(RegistryAuth::Anonymous, false),
        "a",
        DIGEST,
        None,
        None,
        workdir,
    );
    assert_eq!(env.len(), 4, "anonymous: no credential and https: {env:?}");
}

#[test]
fn a_secret_in_stderr_is_redacted() {
    let password = secret();
    let header = crate::inventory::basic_header_value("reader", &password);
    // The password crosses the 500-byte cut of the tail; the header is echoed at the end.
    let stderr = format!(
        "{password}{} could not fetch: Basic {header}\n",
        "e".repeat(490)
    );
    let error = redact(
        tools::Error::Exit {
            code: Some(1),
            stderr,
        },
        &[password.clone(), header],
        Path::new("/tmp/armoury-syft-run"),
    );
    let tools::Error::Exit { stderr, .. } = error else {
        panic!("not an exit error");
    };
    assert!(stderr.len() <= 500, "at most 500 bytes: {}", stderr.len());
    // NOTE: no message prints `stderr`: CodeQL treats it as the password (rust/cleartext-logging).
    assert!(stderr.ends_with("could not fetch: Basic [redacted]\n"));
    assert!(!stderr.contains("s3cr3t") && !stderr.contains(&password[10..]));
    let shown = reason(&Error::Tool(tools::Error::Exit {
        code: Some(1),
        stderr,
    }));
    assert!(shown.starts_with("Syft exited with status 1: "), "{shown}");
    let late = reason(&Error::Tool(tools::Error::TimedOut(Duration::from_secs(
        1200,
    ))));
    assert_eq!(late, "Syft timed out after 20 min and was killed");
    let soon = reason(&Error::Tool(tools::Error::TimedOut(Duration::from_secs(3))));
    assert_eq!(soon, "Syft timed out after 3 s and was killed");
}

#[test]
fn the_sbom_gives_the_syft_version_and_its_packages() {
    let document = serde_json::json!({
        "descriptor": { "name": "syft", "version": "1.57.2" },
        "artifacts": [
            { "name": "musl", "version": "1.2.5-r0", "type": "apk", "purl": "pkg:apk/alpine/musl@1.2.5-r0" },
            { "name": "no-purl", "version": "", "type": "binary", "purl": "" },
            { "name": "", "version": "1", "type": "binary" }
        ]
    });
    let bytes = serde_json::to_vec(&document).unwrap();
    let generated = parse(bytes.clone()).unwrap();
    assert_eq!(
        generated.bytes, bytes,
        "the stored SBOM is Syft's own output"
    );
    assert_eq!(generated.syft_version, "1.57.2");
    let names: Vec<(&str, Option<&str>)> = generated
        .packages
        .iter()
        .map(|package| (package.name.as_str(), package.purl.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("musl", Some("pkg:apk/alpine/musl@1.2.5-r0")),
            ("no-purl", None)
        ]
    );
    assert!(parse(br#"{"descriptor":{"version":""}}"#.to_vec()).is_err());
    assert!(parse(b"not json".to_vec()).is_err());
}

#[test]
fn workers_default_to_the_cpu_limit_and_at_least_two() {
    assert_eq!(workers(None, Some(4)), Ok(4));
    assert_eq!(workers(None, Some(1)), Ok(2), "at least 2");
    assert_eq!(workers(None, None), Ok(2));
    assert_eq!(
        workers(Some(""), Some(3)),
        Ok(3),
        "an empty setting is no setting"
    );
    assert_eq!(workers(Some("6"), Some(2)), Ok(6));
    assert!(workers(Some("0"), Some(2)).is_err());
    assert!(workers(Some("many"), Some(2)).is_err());
}

#[test]
fn the_syft_timeout_defaults_to_20_min_and_refuses_zero() {
    let minutes = |count: u64| Ok(Duration::from_secs(count * 60));
    assert_eq!(syft_timeout(None), minutes(20));
    assert_eq!(
        syft_timeout(Some("")),
        minutes(20),
        "an empty setting is no setting"
    );
    assert_eq!(syft_timeout(Some("30s")), Ok(Duration::from_secs(30)));
    assert_eq!(syft_timeout(Some("5m")), minutes(5));
    for refused in ["0", "0s", "soon", "-5m", "1d", "20"] {
        assert!(syft_timeout(Some(refused)).is_err(), "{refused}");
    }
}

#[test]
fn the_insert_options_pin_queue_uniqueness_and_attempts() {
    let options = Sbom::default_insert_opts();
    assert_eq!(options.max_attempts(), Some(i32::from(i16::MAX)));
    assert_eq!(options.queue(), Some(SBOM_QUEUE));
    let unique = options.unique().unwrap();
    assert!(unique.by_args());
    assert!(
        !unique
            .by_state()
            .unwrap()
            .contains(&riverqueue::JobState::Completed)
    );
}

#[test]
fn the_image_and_the_gate_pin_the_same_syft() {
    let mise = include_str!("../../../../mise.toml");
    let dockerfile = include_str!("../../../Dockerfile");
    let pinned = mise
        .lines()
        .find_map(|line| line.strip_prefix(r#""aqua:anchore/syft" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("mise.toml pins aqua:anchore/syft");
    assert!(
        dockerfile.contains(&format!("ARG SYFT_VERSION={pinned}\n")),
        "the control-plane image installs Syft {pinned}"
    );
    // The image's archive sums are the ones `mise` checked for the same Syft on Linux.
    let lock = include_str!("../../../../mise.lock");
    let section = |header: &str| -> Vec<&str> {
        lock.lines()
            .skip_while(|line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .collect()
    };
    let locked = section(r#"[[tools."aqua:anchore/syft"]]"#);
    assert!(
        locked.contains(&format!(r#"version = "{pinned}""#).as_str()),
        "mise.lock locks Syft {pinned}: {locked:?}"
    );
    for (arch, platform) in [("AMD64", "linux-x64"), ("ARM64", "linux-arm64")] {
        let sum = dockerfile
            .lines()
            .find_map(|line| line.strip_prefix(&format!("ARG SYFT_SHA256_{arch}=")))
            .unwrap_or_default();
        let header = format!(r#"[tools."aqua:anchore/syft"."platforms.{platform}"]"#);
        let checksum = section(&header)
            .into_iter()
            .find_map(|line| line.strip_prefix(r#"checksum = "sha256:"#))
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or_default();
        assert!(
            sum.len() == 64,
            "the image pins the {arch} archive: {sum:?}"
        );
        assert_eq!(
            sum, checksum,
            "{arch}: the image and mise.lock ({platform}) agree"
        );
    }
    assert!(
        dockerfile.contains("syft_${SYFT_VERSION}_linux_${TARGETARCH}.tar.gz")
            && dockerfile.contains("sha256sum -c"),
        "the image checks the archive of its architecture"
    );
    let copies = dockerfile
        .matches("COPY --from=syft /usr/local/bin/syft /usr/local/bin/syft")
        .count();
    assert_eq!(copies, 2, "the dev and the runtime image have Syft");
}

#[test]
fn a_start_removes_the_run_folders_a_killed_process_left() {
    let temp = std::env::temp_dir().join(format!("armoury-sweep-{}", Uuid::now_v7()));
    let left = temp.join(format!("{RUN_FOLDER}{}", Uuid::now_v7()));
    std::fs::create_dir_all(left.join("layers")).unwrap();
    std::fs::write(left.join("layers/blob"), b"layer").unwrap();
    let other = temp.join("armoury-tools-kept");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(sweep_run_folders(&temp), 1);
    assert!(!left.exists(), "the run folder is gone");
    assert!(other.exists(), "another folder stays");
    assert_eq!(sweep_run_folders(&temp.join("absent")), 0);
    std::fs::remove_dir_all(temp).unwrap();
}

#[test]
fn unreadable_credentials_and_a_late_attempt_read_plainly() {
    assert_eq!(
        reason(&Error::Registry(unreadable())),
        "the stored credentials do not open with the configured master key"
    );
    assert_eq!(
        reason(&Error::Late(DEADLINE)),
        "SBOM generation did not finish within 24 min and was stopped"
    );
    let refused = Failure::new(FailureCode::NotFound, "the feed answered 404");
    assert_eq!(
        reason(&Error::Registry(refused)),
        "the registry or feed refused or failed: the feed answered 404"
    );
    assert_eq!(
        reason(&Error::Archive(
            "its checksum does not match the feed's sha1:00".to_owned()
        )),
        "the package archive was refused: its checksum does not match the feed's sha1:00"
    );
}

#[test]
fn an_ordinary_job_keeps_its_args_and_a_recheck_is_its_own_job() {
    let artifact_id = Uuid::nil();
    let plain = serde_json::to_value(Sbom {
        artifact_id,
        recheck: false,
    })
    .unwrap();
    assert_eq!(plain, serde_json::json!({ "artifact_id": artifact_id }));
    let old: Sbom = serde_json::from_value(plain).unwrap();
    assert!(!old.recheck, "a job stored before Story 2.11 is no recheck");
    let recheck = serde_json::to_value(Sbom {
        artifact_id,
        recheck: true,
    })
    .unwrap();
    assert_eq!(recheck["recheck"], true);
}
