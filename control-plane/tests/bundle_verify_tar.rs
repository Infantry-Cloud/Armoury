//! Story 4.5 `armoury bundle verify` tests of the tar file itself (no database; a created fleet
//! bundle, the pinned cosign): an added, removed, repeated or reordered entry, a changed header,
//! padding or end, a cut file, an oversized manifest or signature and too many entries each fail
//! (architecture item 2).

use crate::blackbox::{
    TestResult,
    bundle::{
        Fleet,
        archive::{BLOCK, ENTRIES, SIGNATURE, entry_like, raw, verified, written},
    },
};

/// A change to the bytes of a tar file.
type Change<'a> = dyn Fn(&mut Vec<u8>) + 'a;

#[test]
fn an_added_removed_or_repeated_entry_fails() -> TestResult {
    let fleet = Fleet::create("entries")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();
    // The control: the same entries, put together again, verify.
    let run = fleet.verify(&written(folder, &parts)?)?;
    assert_eq!(run.code, Some(0), "the same entries:\n{}", run.stderr);

    let kev = entries
        .iter()
        .position(|entry| entry.path.starts_with("components/kev/"))
        .ok_or("the bundle has a KEV file")?;
    let model = &entries[kev];
    let without = |index: usize| -> Vec<&[u8]> {
        let mut parts = parts.clone();
        parts.remove(index);
        parts
    };
    let with = |extra: &'_ [u8]| -> Vec<Vec<u8>> {
        parts
            .iter()
            .map(|part| part.to_vec())
            .chain([extra.to_vec()])
            .collect()
    };
    let regular = tar::EntryType::Regular;
    let added = entry_like(model, b"components/kev/extra.json", regular, b"{}")?;
    let link = entry_like(model, b"components/kev/link", tar::EntryType::Symlink, b"")?;
    let parent = entry_like(model, b"components/../outside", regular, b"{}")?;
    let absolute = entry_like(model, b"/outside", regular, b"{}")?;
    // Each case and the entry that its reason names.
    let cases: [(&str, Vec<Vec<u8>>, &str); 7] = [
        (
            "a component file removed",
            without(kev).iter().map(|part| part.to_vec()).collect(),
            &model.path,
        ),
        (
            "the signature removed",
            without(1).iter().map(|part| part.to_vec()).collect(),
            SIGNATURE,
        ),
        ("a component file repeated", with(parts[kev]), &model.path),
        (
            "a file that the manifest does not list",
            with(&added),
            "components/kev/extra.json",
        ),
        ("a link", with(&link), "components/kev/link"),
        ("a path with `..`", with(&parent), "components/../outside"),
        ("an absolute path", with(&absolute), "/outside"),
    ];
    for (what, parts, named) in &cases {
        let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        let run = fleet.verify(&written(folder, &parts)?)?;
        assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stdout);
        assert!(run.reason_holds(&[named]), "{what}:\n{}", run.stderr);
    }
    Ok(())
}

#[test]
fn a_changed_header_padding_or_end_fails() -> TestResult {
    let fleet = Fleet::create("tarbytes")?;
    let (tar, entries) = verified(&fleet)?;
    let changed = fleet.operator.work.path.join("changed.tar");
    let kev = entries
        .iter()
        .find(|entry| entry.path.starts_with("components/kev/"))
        .ok_or("the bundle has a KEV file")?;
    let padded = entries
        .iter()
        .find(|entry| entry.bytes.len() % BLOCK != 0)
        .ok_or("an entry has padding")?;
    // A header field is changed with its checksum made right again, so tar itself reads it.
    let mut mode = kev.header.clone();
    mode.set_mode(0o600);
    mode.set_cksum();
    let header = |bytes: &mut Vec<u8>, header: &tar::Header| {
        bytes[kev.header_at..kev.header_at + BLOCK].copy_from_slice(header.as_bytes());
    };
    let mut mtime = kev.header.clone();
    mtime.set_mtime(kev.header.mtime()? + 1);
    mtime.set_cksum();
    // Every header a minute later: the headers agree with each other, not with the signed manifest.
    let later: Vec<tar::Header> = entries
        .iter()
        .map(|entry| {
            let mut header = entry.header.clone();
            header.set_mtime(entry.header.mtime()? + 60);
            header.set_cksum();
            Ok(header)
        })
        .collect::<TestResult<_>>()?;
    // One byte of the owner, its checksum made right; one of the user name after the type flag, its
    // checksum left as it was, so the header's first 156 bytes are unchanged.
    let byte_at = |at: usize, value: u8, checksum: bool| -> TestResult<tar::Header> {
        let mut changed = kev.header.clone();
        changed.as_mut_bytes()[at] = value;
        if checksum {
            changed.set_cksum();
        }
        assert_ne!(
            changed.as_bytes(),
            kev.header.as_bytes(),
            "byte {at} changed"
        );
        Ok(changed)
    };
    let (owner, user) = (byte_at(108, b'1', true)?, byte_at(265, b'x', false)?);
    let last_padding = padded.data_at + padded.bytes.len().div_ceil(BLOCK) * BLOCK - 1;
    let regular = tar::EntryType::Regular;
    let renamed = entry_like(&entries[0], b"manifest.jsoo", regular, &entries[0].bytes)?;
    let end = "two zero blocks";
    // A non-zero end block reads as one more header, after the last entry.
    let after_last = format!("entry {ENTRIES}: ");
    // Each case and the parts of its reason: the entry or the file, and why.
    let cases: [(&str, &Change, &[&str]); 15] = [
        ("the mode", &|bytes| header(bytes, &mode), &[&kev.path]),
        ("the mtime", &|bytes| header(bytes, &mtime), &[&kev.path]),
        ("the owner", &|bytes| header(bytes, &owner), &[&kev.path]),
        (
            "a byte after the type flag",
            &|bytes| header(bytes, &user),
            &[&kev.path],
        ),
        (
            "the mtime of every entry",
            &|bytes| {
                for (entry, header) in entries.iter().zip(&later) {
                    bytes[entry.header_at..entry.header_at + BLOCK]
                        .copy_from_slice(header.as_bytes());
                }
            },
            &["manifest.json: ", "created_at"],
        ),
        (
            "the name of the first entry",
            &|bytes| bytes[..BLOCK].copy_from_slice(&renamed[..BLOCK]),
            &["manifest.json: ", "manifest.jsoo"],
        ),
        (
            "a padding byte",
            &|bytes| bytes[padded.data_at + padded.bytes.len()] = 1,
            &[&padded.path],
        ),
        (
            "the last padding byte",
            &|bytes| bytes[last_padding] = 1,
            &[&padded.path],
        ),
        (
            "byte 1 of the first zero block",
            &|bytes| {
                let at = bytes.len() - 2 * BLOCK + 1;
                bytes[at] = 1;
            },
            &[&after_last],
        ),
        (
            "a cut in the middle of an entry",
            &|bytes| bytes.truncate(kev.data_at + kev.bytes.len() / 2),
            &[&kev.path, "cut short"],
        ),
        (
            "one zero block at the end",
            &|bytes| bytes.truncate(bytes.len() - BLOCK),
            &["changed.tar: ", end],
        ),
        (
            "no zero block at the end",
            &|bytes| bytes.truncate(bytes.len() - 2 * BLOCK),
            &["changed.tar: ", "not a readable tar file"],
        ),
        (
            "three zero blocks at the end",
            &|bytes| bytes.resize(bytes.len() + BLOCK, 0),
            &["changed.tar: ", end],
        ),
        (
            "a byte in the last zero block",
            &|bytes| {
                let at = bytes.len() - 1;
                bytes[at] = 1;
            },
            &["changed.tar: ", end],
        ),
        (
            "bytes after the end marker",
            &|bytes| bytes.extend_from_slice(b"appended"),
            &["changed.tar: ", end],
        ),
    ];
    for (what, change, reason) in cases {
        let mut bytes = tar.clone();
        change(&mut bytes);
        std::fs::write(&changed, bytes)?;
        let run = fleet.verify(&changed)?;
        assert!(run.refused(), "{what}: {:?}\n{}", run.code, run.stderr);
        assert!(run.reason_holds(reason), "{what}:\n{}", run.stderr);
    }
    Ok(())
}

#[test]
fn a_reordered_oversized_or_crowded_bundle_fails() -> TestResult {
    let fleet = Fleet::create("tarshape")?;
    let (tar, entries) = verified(&fleet)?;
    let folder = &fleet.operator.work.path;
    let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();

    let mut swapped = parts.clone();
    swapped.swap(2, 3);
    let run = fleet.verify(&written(folder, &swapped)?)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(
        run.reason_holds(&[&entries[3].path, "order"]),
        "{}",
        run.stderr
    );

    // A manifest one byte over the 1 MiB cap.
    let regular = tar::EntryType::Regular;
    let large = vec![b' '; (1 << 20) + 1];
    let manifest = entry_like(&entries[0], b"manifest.json", regular, &large)?;
    let mut oversized = parts.clone();
    oversized[0] = &manifest;
    let run = fleet.verify(&written(folder, &oversized)?)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(
        run.reason_holds(&["manifest.json", "larger"]),
        "{}",
        run.stderr
    );

    // A signature one byte over the 64 KiB cap.
    let large = vec![b' '; (64 << 10) + 1];
    let signature = entry_like(&entries[1], SIGNATURE.as_bytes(), regular, &large)?;
    let mut oversized = parts.clone();
    oversized[1] = &signature;
    let run = fleet.verify(&written(folder, &oversized)?)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(
        run.reason_holds(&[&format!("{SIGNATURE}: "), "larger"]),
        "{}",
        run.stderr
    );

    // 257 entries: the bundle's eight and 249 more, each a new path.
    let extra: Vec<Vec<u8>> = (0..249)
        .map(|n| {
            let name = format!("components/kev/extra-{n}.json");
            entry_like(&entries[2], name.as_bytes(), regular, b"{}")
        })
        .collect::<TestResult<_>>()?;
    let mut crowded = parts.clone();
    crowded.extend(extra.iter().map(Vec::as_slice));
    let run = fleet.verify(&written(folder, &crowded)?)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stdout);
    assert!(
        run.reason_holds(&["extra-248.json", "too many entries"]),
        "{}",
        run.stderr
    );
    Ok(())
}
