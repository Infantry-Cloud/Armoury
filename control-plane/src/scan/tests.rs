//! Unit tests of the scan job: Grype's one fixed call, the pins, the job options and the reasons.

use std::path::Path;

use super::*;

#[test]
fn grype_gets_one_fixed_call() {
    let folder = Path::new("/tmp/armoury-grype-run");
    let db = Path::new("/var/lib/armoury/feeds/grype/v6.1.10_2026-12-05T06:20:24Z");
    let (args, env) = grype_call(folder, db);
    // AC 9: only the run folder and the DB folder vary; no flag, file or value from elsewhere.
    assert_eq!(
        args,
        [
            "sbom:/tmp/armoury-grype-run/sbom.json",
            "-o",
            "json",
            "--by-cve"
        ]
    );
    let expected: Vec<(String, String)> = [
        ("HOME", "/tmp/armoury-grype-run"),
        ("TMPDIR", "/tmp/armoury-grype-run"),
        (
            "GRYPE_DB_CACHE_DIR",
            "/var/lib/armoury/feeds/grype/v6.1.10_2026-12-05T06:20:24Z",
        ),
        ("GRYPE_DB_AUTO_UPDATE", "false"),
        ("GRYPE_CHECK_FOR_APP_UPDATE", "false"),
        ("GRYPE_DB_VALIDATE_AGE", "false"),
        ("GRYPE_DB_VALIDATE_BY_HASH_ON_START", "false"),
        ("GOMAXPROCS", "1"),
        ("GOGC", "400"),
    ]
    .iter()
    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
    .collect();
    assert_eq!(env, expected);
}

#[test]
fn scan_workers_follow_the_cpus_unless_set_and_are_never_zero() {
    assert_eq!(workers(None, Some(8)), Ok(8), "the CPU limit of the Pod");
    assert_eq!(workers(Some(" "), Some(4)), Ok(4), "an empty Helm value");
    assert_eq!(workers(None, Some(1)), Ok(2), "at least two");
    assert_eq!(workers(None, None), Ok(2));
    assert_eq!(workers(Some("3"), Some(8)), Ok(3), "the setting wins");
    for refused in ["0", "-1", "many"] {
        assert!(workers(Some(refused), Some(8)).is_err(), "{refused}");
    }
}

#[test]
fn the_insert_options_pin_queue_uniqueness_and_attempts() {
    let options = Scan::default_insert_opts();
    assert_eq!(options.max_attempts(), Some(i32::from(i16::MAX)));
    assert_eq!(options.queue(), Some(QUEUE));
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
fn the_image_builds_the_grype_of_the_gate_with_the_hash_fix() {
    let mise = include_str!("../../../mise.toml");
    let dockerfile = include_str!("../../Dockerfile");
    let pinned = mise
        .lines()
        .find_map(|line| line.strip_prefix(r#""aqua:anchore/grype" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("mise.toml pins aqua:anchore/grype");
    assert!(
        dockerfile.contains(&format!("ARG GRYPE_VERSION={pinned}\n")),
        "the control-plane image builds Grype {pinned}"
    );
    let sum = dockerfile
        .lines()
        .find_map(|line| line.strip_prefix("ARG GRYPE_SOURCE_SHA256="))
        .unwrap_or_default();
    assert!(
        sum.len() == 64 && sum.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "the image pins the source archive: {sum:?}"
    );
    for step in [
        "https://github.com/anchore/grype/archive/refs/tags/v${GRYPE_VERSION}.tar.gz",
        "sha256sum -c /tmp/grype.sha256",
        "COPY control-plane/grype/skip-unused-db-hash.patch /tmp/skip-unused-db-hash.patch",
        "git apply /tmp/skip-unused-db-hash.patch",
        "go test ./grype/db/v6/installation/",
        "-X main.version=${GRYPE_VERSION}+pr3947",
    ] {
        assert!(dockerfile.contains(step), "the image build has {step:?}");
    }
    // Without the fix, `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` still hashes the DB; the build runs this test.
    let patch = include_str!("../../grype/skip-unused-db-hash.patch");
    assert!(patch.contains("+func TestCurator_Status_ValidateChecksum("));
    let copies = dockerfile
        .matches("COPY --from=grype /usr/local/bin/grype /usr/local/bin/grype")
        .count();
    assert_eq!(copies, 2, "the dev and the runtime image have Grype");
}

#[test]
fn failures_read_plainly() {
    assert_eq!(
        reason(&Error::Late(DEADLINE)),
        "the scan did not finish within 11 min and was stopped"
    );
    assert_eq!(
        reason(&Error::Tool(tools::Error::TimedOut(GRYPE_TIMEOUT))),
        "Grype timed out after 10 min and was killed"
    );
    assert_eq!(
        reason(&Error::Tool(tools::Error::Exit {
            code: Some(1),
            stderr: "failed to load the DB".to_owned()
        })),
        "Grype exited with status 1: failed to load the DB"
    );
    let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    assert_eq!(
        reason(&Error::Feeds(feeds::Error::Io(denied()))),
        "Armoury could not read its vulnerability database folder: the feeds folder: permission denied"
    );
    assert_eq!(
        reason(&Error::RunFolder(denied())),
        "Armoury could not write the SBOM into Grype's run folder: permission denied"
    );
}
