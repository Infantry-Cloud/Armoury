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
    ]
    .iter()
    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
    .collect();
    assert_eq!(env, expected);
}

#[test]
fn scan_workers_are_two_unless_set_and_never_zero() {
    assert_eq!(workers(None), Ok(2));
    assert_eq!(workers(Some(" ")), Ok(2), "an empty Helm value");
    assert_eq!(workers(Some("8")), Ok(8));
    assert!(workers(Some("0")).is_err());
    assert!(workers(Some("-1")).is_err());
    assert!(workers(Some("many")).is_err());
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
fn the_image_and_the_gate_pin_the_same_grype() {
    let mise = include_str!("../../../mise.toml");
    let dockerfile = include_str!("../../Dockerfile");
    let pinned = mise
        .lines()
        .find_map(|line| line.strip_prefix(r#""aqua:anchore/grype" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("mise.toml pins aqua:anchore/grype");
    assert!(
        dockerfile.contains(&format!("ARG GRYPE_VERSION={pinned}\n")),
        "the control-plane image installs Grype {pinned}"
    );
    // The image's archive sums are the ones `mise` checked for the same Grype on Linux.
    let lock = include_str!("../../../mise.lock");
    let section = |header: &str| -> Vec<&str> {
        lock.lines()
            .skip_while(|line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .collect()
    };
    let locked = section(r#"[[tools."aqua:anchore/grype"]]"#);
    assert!(
        locked.contains(&format!(r#"version = "{pinned}""#).as_str()),
        "mise.lock locks Grype {pinned}: {locked:?}"
    );
    for (arch, platform) in [("AMD64", "linux-x64"), ("ARM64", "linux-arm64")] {
        let sum = dockerfile
            .lines()
            .find_map(|line| line.strip_prefix(&format!("ARG GRYPE_SHA256_{arch}=")))
            .unwrap_or_default();
        let header = format!(r#"[tools."aqua:anchore/grype"."platforms.{platform}"]"#);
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
        dockerfile.contains("grype_${GRYPE_VERSION}_linux_${TARGETARCH}.tar.gz")
            && dockerfile.contains("sha256sum -c /tmp/grype.sha256"),
        "the image checks the archive of its architecture"
    );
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
