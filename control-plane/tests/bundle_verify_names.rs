//! Story 4.5 `armoury bundle verify` with a hostile entry name or unsigned manifest text (no database;
//! a created fleet bundle, the pinned cosign): neither reaches the terminal.

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet,
        archive::{entry_like, raw, verified, written},
    },
};

#[test]
fn hostile_names_and_unsigned_text_never_reach_the_terminal() -> TestResult {
    let fleet = Fleet::create("names")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
    let manifest = entries[0].bytes.as_slice();
    // Forged success lines, cursor and erase sequences, a right-to-left override with no control byte,
    // a space and DEL; then manifest text that nobody signed, whose unknown field holds an escape.
    let cases: [(&str, &[u8], &[u8], &str); 7] = [
        (
            "control characters",
            b"x\nfleet.tar verifies\x1b[2K",
            manifest,
            "entry 0: ",
        ),
        (
            "a bidi override",
            "x\u{202e}gnp.rat.teelf".as_bytes(),
            manifest,
            "entry 0: ",
        ),
        (
            "a cursor-up and erase",
            b"x\x1b[1A\x1b[2K",
            manifest,
            "entry 0: ",
        ),
        (
            "a carriage return",
            b"x\rfleet.tar verifies",
            manifest,
            "entry 0: ",
        ),
        ("a space", b"fleet.tar verifies", manifest, "entry 0: "),
        ("DEL", b"x\x7f", manifest, "entry 0: "),
        (
            "an unsigned manifest",
            b"manifest.json",
            br#"{"x\u001b[2K":1}"#,
            "manifest.json: its signature does not verify",
        ),
    ];
    for (what, name, data, named) in cases {
        let hostile = entry_like(&entries[0], name, tar::EntryType::Regular, data)?;
        let mut first = parts.clone();
        first[0] = &hostile;
        let run = fleet.verify(&written(folder, &first)?)?;
        assert!(run.refused(), "{what}: {:?}\n{:?}", run.code, run.stderr);
        assert_eq!(run.stdout, "", "{what}");
        let unsafe_text = run.stderr.chars().any(|character| {
            !character.is_ascii() || (character.is_control() && character != '\n')
        });
        assert!(
            !unsafe_text,
            "{what}: unsafe text on stderr: {:?}",
            run.stderr
        );
        let foreign = run
            .stderr
            .lines()
            .any(|line| !line.starts_with('{') && !line.starts_with("armoury bundle: "));
        assert!(
            !foreign,
            "{what}: a line that is no log or reason: {:?}",
            run.stderr
        );
        let reason = matches!(run.reasons().as_slice(), [reason] if reason.starts_with(named));
        assert!(reason, "{what}: {named}: {:?}", run.stderr);
    }
    Ok(())
}
