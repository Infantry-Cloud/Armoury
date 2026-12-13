//! Story 4.5 `armoury bundle verify` with a hostile entry name (no database; a created fleet bundle,
//! the pinned cosign): the name never reaches the terminal, and the entry is named by its index.

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet,
        archive::{entry_like, raw, verified, written},
    },
};

#[test]
fn a_hostile_entry_name_never_reaches_the_terminal() -> TestResult {
    let fleet = Fleet::create("names")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
    // A forged success line and an erase sequence; a right-to-left override with no control byte.
    let names: [(&str, &[u8]); 2] = [
        ("control characters", b"x\nfleet.tar verifies\x1b[2K"),
        ("a bidi override", "x\u{202e}gnp.rat.teelf".as_bytes()),
    ];
    for (what, name) in names {
        let hostile = entry_like(
            &entries[0],
            name,
            tar::EntryType::Regular,
            &entries[0].bytes,
        )?;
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
        assert!(run.reason_holds(&["entry 0: "]), "{what}: {:?}", run.stderr);
    }
    Ok(())
}
