//! Story 4.5 signature form (no database; the pinned cosign behind a wrapper): a cosign build that writes
//! its Sigstore bundle with spaces still gives the compact signature entry (architecture item 6).

use std::os::unix::fs::PermissionsExt;

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet, Operator,
        archive::{SIGNATURE, entries},
        cosign, with,
    },
};

#[test]
fn a_spaced_signature_from_cosign_is_written_compact() -> TestResult {
    let operator = Operator::ready("spaced")?;
    // The real cosign, then a space after each comma of the `--bundle` file of `sign-blob`, as the
    // Linux builds of cosign 3.1.6 write it; the last spaced file is kept to show that it ran.
    let seen = operator.work.folder("seen")?;
    let wrapper = seen.join("cosign");
    std::fs::write(
        &wrapper,
        format!(
            r#"#!/bin/sh
'{real}' "$@" || exit $?
case "$1" in sign-blob) ;; *) exit 0 ;; esac
previous=
for arg in "$@"; do
  if [ "$previous" = --bundle ]; then bundle="$arg"; fi
  previous="$arg"
done
/usr/bin/sed 's/, */, /g' "$bundle" > "$bundle.spaced" && /bin/mv "$bundle.spaced" "$bundle"
/bin/cp "$bundle" '{seen}/spaced'
"#,
            real = cosign()?.display(),
            seen = seen.display(),
        ),
    )?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
    let env = with(
        &operator.env()?,
        "ARMOURY_TEST_COSIGN",
        Some(&wrapper.display().to_string()),
    );
    let fleet = Fleet::create_with(operator, &env)?;

    let spaced = std::fs::read_to_string(seen.join("spaced"))?;
    assert!(spaced.contains(", "), "the wrapper spaced it: {spaced}");
    let entries = entries(&std::fs::read(&fleet.bundle)?)?;
    let signature = entries
        .get(1)
        .filter(|entry| entry.path == SIGNATURE)
        .ok_or("the second entry is the signature")?;
    let text = String::from_utf8(signature.bytes.clone())?;
    assert!(!text.contains(' '), "the compact form: {text}");
    assert_eq!(
        text.trim_end(),
        spaced.replace(", ", ",").trim_end(),
        "the same signature, without the spaces"
    );

    // The real cosign verifies the bundle as written.
    let run = fleet.verify(&fleet.bundle)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(())
}
