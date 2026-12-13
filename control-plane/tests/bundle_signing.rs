//! Story 4.5 signing tests (no database; the pinned cosign): the manifest is signed as architecture
//! "Offline feed bundles" items 6 and 7 say, the printed command verifies the bundle, the key password
//! reaches cosign only through its environment, and the image carries the pinned cosign.

use std::{
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, Operator,
        archive::{SIGNATURE, entries, manifest},
        bundle, cosign, cosign_only,
        sources::{EPSS_DATE, KEV_VERSION, SCOPE_NEWEST},
        with,
    },
    scan::DB_VERSION,
    secret,
};

/// A proxy on port 1, which refuses every connection: a cosign call that needs the network fails.
const NO_NETWORK: &str = "http://127.0.0.1:1";

/// `cosign verify-blob` as architecture item 7 gives it, with no way out to the network.
fn cosign_verifies(folder: &Path, public: &Path) -> TestResult<bool> {
    let status = Command::new(cosign()?)
        .env_clear()
        .env("HOME", folder)
        .env("HTTPS_PROXY", NO_NETWORK)
        .env("HTTP_PROXY", NO_NETWORK)
        .current_dir(folder)
        .args(["verify-blob", "--key"])
        .arg(public)
        .args([
            "--bundle",
            SIGNATURE,
            "--insecure-ignore-tlog=true",
            "manifest.json",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

#[test]
fn the_manifest_is_signed_and_the_printed_command_verifies() -> TestResult {
    let fleet = Fleet::create("signed")?;
    let (operator, stdout) = (&fleet.operator, &fleet.run.stdout);
    let bundle_path = fleet.bundle.display().to_string();

    // stdout: the bundle, each component with its version, then the command that verifies it with
    // the public key beside the signing key.
    let size = std::fs::metadata(&fleet.bundle)?.len();
    let first = stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains(&bundle_path) && first.contains(&format!("({size} bytes)")),
        "{stdout}"
    );
    let today = operator.sources.today.to_string();
    for (name, version) in [
        ("grype_db", DB_VERSION),
        ("kev", KEV_VERSION),
        ("epss", EPSS_DATE),
        ("cve_list", today.as_str()),
        ("osv", SCOPE_NEWEST),
    ] {
        assert!(
            stdout
                .lines()
                .any(|line| line.contains(name) && line.contains(version)),
            "a line with {name} and {version}:\n{stdout}"
        );
    }
    let printed = format!(
        "armoury bundle verify --key {} {bundle_path}",
        operator.keys.public.display()
    );
    let last = stdout.lines().map(str::trim).rfind(|line| !line.is_empty());
    assert_eq!(last, Some(printed.as_str()), "{stdout}");
    let args: Vec<&str> = printed.split(' ').skip(2).collect();
    let run = bundle(&operator.work.path, &args, &cosign_only(&cosign()?))?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);

    // cosign itself verifies the manifest's exact bytes, offline, and refuses another manifest.
    let entries = entries(&std::fs::read(&fleet.bundle)?)?;
    let signed = operator.work.folder("signed")?;
    let signature = &entries
        .get(1)
        .filter(|entry| entry.path == SIGNATURE)
        .ok_or("the second entry is the signature")?
        .bytes;
    std::fs::write(signed.join(SIGNATURE), signature)?;
    std::fs::write(signed.join("manifest.json"), &entries[0].bytes)?;
    assert!(cosign_verifies(&signed, &operator.keys.public)?);
    let mut changed = manifest(&entries)?;
    changed["created_by"] = Value::from("another");
    std::fs::write(signed.join("manifest.json"), changed.to_string())?;
    assert!(!cosign_verifies(&signed, &operator.keys.public)?);

    // A Sigstore bundle v0.3 with a public-key hint: no certificate, no transparency log entry.
    let signature: Value = serde_json::from_slice(signature)?;
    assert_eq!(
        signature["mediaType"],
        "application/vnd.dev.sigstore.bundle.v0.3+json"
    );
    let material = &signature["verificationMaterial"];
    assert!(material["publicKey"]["hint"].is_string(), "{material}");
    let logged = material["tlogEntries"]
        .as_array()
        .is_some_and(|entries| !entries.is_empty());
    assert!(
        !logged && material.get("certificate").is_none(),
        "{material}"
    );
    Ok(())
}

#[test]
fn the_key_password_reaches_cosign_only_through_its_environment() -> TestResult {
    let operator = Operator::ready("password")?;
    // A cosign that writes down its arguments, variable names and folders, then runs the real one.
    let seen = operator.work.folder("seen")?;
    let wrapper = seen.join("cosign");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{seen}/arguments'\n/usr/bin/env | /usr/bin/cut -d= -f1 >> '{seen}/variables'\necho \"$HOME|$TMPDIR\" >> '{seen}/homes'\nexec '{real}' \"$@\"\n",
            seen = seen.display(),
            real = cosign()?.display()
        ),
    )?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
    let canary = secret();
    let env = with(
        &with(
            &operator.env()?,
            "ARMOURY_TEST_COSIGN",
            Some(&wrapper.display().to_string()),
        ),
        "ARMOURY_DB_PASSWORD",
        Some(&canary),
    );
    let fleet = Fleet::create_with(operator, &env)?;
    let keys = &fleet.operator.keys;

    // The key is encrypted and stdin is closed, so a signature shows that cosign had the password.
    let arguments = std::fs::read_to_string(seen.join("arguments"))?;
    let signing: Vec<&str> = arguments
        .lines()
        .filter(|line| line.split(' ').any(|word| word == "sign-blob"))
        .collect();
    // A probe before the downloads, then the manifest.
    assert_eq!(signing.len(), 2, "two sign-blob calls: {arguments}");
    for (signing, flag) in signing.iter().flat_map(|signing| {
        [
            format!("--key {}", keys.private.display()),
            "--use-signing-config=false".to_owned(),
            "--tlog-upload=false".to_owned(),
            "--bundle ".to_owned(),
        ]
        .map(|flag| (signing, flag))
    }) {
        assert!(signing.contains(&flag), "{flag} in: {signing}");
    }
    let variables = std::fs::read_to_string(seen.join("variables"))?;
    let has = |name: &str| variables.lines().any(|line| line == name);
    assert!(has("COSIGN_PASSWORD"), "{variables}");
    // cosign gets a cleared environment: no setting of the control plane.
    assert!(!has("ARMOURY_DB_PASSWORD"), "{variables}");
    // Its home and temporary folder are its own run folder, never the shared scratch folder.
    let homes = std::fs::read_to_string(seen.join("homes"))?;
    let own = |line: &str| {
        let (home, tmp) = line.split_once('|').unwrap_or_default();
        let name = Path::new(home).file_name().and_then(|name| name.to_str());
        home == tmp && name.is_some_and(|name| name.starts_with("armoury-signing-"))
    };
    assert!(
        homes.lines().count() == 2 && homes.lines().all(own),
        "{homes}"
    );
    // One new folder for each call, removed after it.
    let folders: std::collections::BTreeSet<&str> = homes.lines().collect();
    assert_eq!(folders.len(), 2, "{homes}");
    let gone = |line: &str| line.split('|').all(|folder| !Path::new(folder).exists());
    assert!(homes.lines().all(gone), "a cosign folder stays: {homes}");
    for (what, text) in [
        ("the arguments", &arguments),
        ("stdout", &fleet.run.stdout),
        ("stderr", &fleet.run.stderr),
    ] {
        assert!(
            !text.contains(&keys.password) && !text.contains(&canary),
            "{what} hold a secret"
        );
    }

    // `verify`, through the same wrapper, runs the offline check of architecture item 7.
    let args = [
        "verify".to_owned(),
        "--key".to_owned(),
        keys.public.display().to_string(),
        fleet.bundle.display().to_string(),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let run = bundle(&fleet.operator.work.path, &args, &cosign_only(&wrapper))?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let arguments = std::fs::read_to_string(seen.join("arguments"))?;
    let verifying = arguments
        .lines()
        .find(|line| line.split(' ').any(|word| word == "verify-blob"))
        .ok_or_else(|| format!("no verify-blob call: {arguments}"))?;
    for flag in [
        format!("--key {}", keys.public.display()),
        "--insecure-ignore-tlog=true".to_owned(),
        "--bundle ".to_owned(),
    ] {
        assert!(verifying.contains(&flag), "{flag} in: {verifying}");
    }
    let homes = std::fs::read_to_string(seen.join("homes"))?;
    let verified = homes.lines().nth(2).ok_or("no folder of verify-blob")?;
    assert!(own(verified) && gone(verified), "{homes}");
    Ok(())
}

#[test]
fn the_image_and_the_gate_pin_the_same_cosign() {
    let mise = include_str!("../../mise.toml");
    let dockerfile = include_str!("../Dockerfile");
    let pinned = mise
        .lines()
        .find_map(|line| line.strip_prefix(r#""github:sigstore/cosign" = ""#))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("mise.toml pins github:sigstore/cosign");
    assert!(
        dockerfile.contains(&format!("ARG COSIGN_VERSION={pinned}\n")),
        "the control-plane image installs cosign {pinned}"
    );
    // The image's sums are the ones `mise` checked for the same cosign on Linux.
    let lock = include_str!("../../mise.lock");
    let section = |header: &str| -> Vec<&str> {
        lock.lines()
            .skip_while(|line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .collect()
    };
    let locked = section(r#"[[tools."github:sigstore/cosign"]]"#);
    assert!(
        locked.contains(&format!(r#"version = "{pinned}""#).as_str()),
        "mise.lock locks cosign {pinned}: {locked:?}"
    );
    for (arch, platform) in [("AMD64", "linux-x64"), ("ARM64", "linux-arm64")] {
        let sum = dockerfile
            .lines()
            .find_map(|line| line.strip_prefix(&format!("ARG COSIGN_SHA256_{arch}=")))
            .unwrap_or_default();
        let header = format!(r#"[tools."github:sigstore/cosign"."platforms.{platform}"]"#);
        let checksum = section(&header)
            .into_iter()
            .find_map(|line| line.strip_prefix(r#"checksum = "sha256:"#))
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or_default();
        assert!(sum.len() == 64, "the image pins the {arch} binary: {sum:?}");
        assert_eq!(
            sum, checksum,
            "{arch}: the image and mise.lock ({platform}) agree"
        );
    }
    // The cosign stage's own lines: the Syft and Grype stages check a sum too.
    let stage: Vec<&str> = dockerfile
        .lines()
        .skip_while(|line| !(line.starts_with("FROM ") && line.ends_with(" AS cosign")))
        .skip(1)
        .take_while(|line| !line.starts_with("FROM "))
        .collect();
    assert!(
        stage.iter().any(|line| line.contains(
            "https://github.com/sigstore/cosign/releases/download/v${COSIGN_VERSION}/cosign-linux-${TARGETARCH}"
        )),
        "the cosign stage downloads the binary of its architecture: {stage:?}"
    );
    // Whole lines, in this order: with `set -eu` a failed check stops the build before cosign runs.
    let mut after = 0;
    for needed in [
        r"RUN set -eu; \",
        r#"amd64) sum="$COSIGN_SHA256_AMD64" ;; \"#,
        r#"arm64) sum="$COSIGN_SHA256_ARM64" ;; \"#,
        r#"echo "$sum  /usr/local/bin/cosign" >/tmp/cosign.sha256; \"#,
        r"sha256sum -c /tmp/cosign.sha256; \",
        "/usr/local/bin/cosign version",
    ] {
        let at = stage.iter().position(|line| line.trim() == needed);
        assert!(
            at.is_some_and(|at| at >= after),
            "the cosign stage has the line {needed:?} after the one before: {stage:?}"
        );
        after = at.unwrap_or_default();
    }
    // The dev image and the final image (the last stage) each carry it.
    let copy = "COPY --from=cosign /usr/local/bin/cosign /usr/local/bin/cosign";
    let copies = |stage: &[&str]| stage.iter().filter(|line| line.trim() == copy).count();
    let lines: Vec<&str> = dockerfile.lines().collect();
    let dev: Vec<&str> = lines
        .iter()
        .skip_while(|line| !(line.starts_with("FROM ") && line.ends_with(" AS dev")))
        .skip(1)
        .take_while(|line| !line.starts_with("FROM "))
        .copied()
        .collect();
    let last = lines
        .iter()
        .rposition(|line| line.starts_with("FROM "))
        .unwrap_or_default();
    assert!(!dev.is_empty(), "a stage named dev");
    assert_eq!(copies(&dev), 1, "the dev stage copies cosign");
    assert_eq!(
        copies(&lines[last + 1..]),
        1,
        "the final image copies cosign"
    );
}
