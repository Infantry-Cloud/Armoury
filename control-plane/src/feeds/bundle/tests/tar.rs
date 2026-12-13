//! The tar bytes of a bundle (architecture "Offline feed bundles", item 2): the one ustar header that
//! `create` writes, and `verify` refusing a change to any byte that is not entry data.

use crate::{
    feeds::bundle::{
        create::{header, write_tar},
        manifest::{MANIFEST, SIGNATURE},
        verify::read_entries,
    },
    tools::RunFolder,
};

const BLOCK: usize = 512;
const MTIME: i64 = 1_765_000_000;

/// `text` at `at` in `block`.
fn put(block: &mut [u8], at: usize, text: &[u8]) {
    block[at..at + text.len()].copy_from_slice(text);
}

/// Writes the ustar checksum: the byte sum with the checksum field read as eight spaces.
fn put_checksum(block: &mut [u8]) {
    put(block, 148, b"        ");
    let sum: u32 = block[..BLOCK].iter().map(|byte| u32::from(*byte)).sum();
    put(block, 148, format!("{sum:07o}\0").as_bytes());
}

#[test]
fn a_bundle_header_is_the_one_ustar_header() {
    let mut golden = [0_u8; BLOCK];
    put(&mut golden, 0, b"manifest.json");
    put(&mut golden, 100, b"0000644\0");
    put(&mut golden, 124, b"00000000003\0");
    put(&mut golden, 136, b"15114741500\0");
    put(&mut golden, 156, b"0");
    put(&mut golden, 257, b"ustar\0");
    put(&mut golden, 263, b"00");
    put_checksum(&mut golden);
    let written = header("manifest.json", 3, MTIME).unwrap();
    assert_eq!(written.as_bytes()[..], golden[..]);
}

#[test]
fn a_change_to_any_byte_that_is_not_entry_data_is_refused() {
    let folder = RunFolder::create(&std::env::temp_dir(), "armoury-bundle-test-").unwrap();
    let root = folder.path().join("staging");
    std::fs::create_dir_all(root.join("components/kev")).unwrap();
    let kev = "components/kev/kev.json".to_owned();
    // Sizes that need padding, and one of exactly one block.
    let files: [(&str, usize); 3] = [(MANIFEST, 700), (SIGNATURE, 3), (&kev, BLOCK)];
    for (path, size) in files {
        std::fs::write(root.join(path), vec![b'a'; size]).unwrap();
    }
    let bundle = folder.path().join("bundle.tar");
    write_tar(&bundle, &root, std::slice::from_ref(&kev), MTIME).unwrap();
    let tar = std::fs::read(&bundle).unwrap();
    assert!(read_entries(&bundle).is_ok(), "the tar as written");

    let mut data = Vec::new();
    let mut at = 0;
    for (_, size) in files {
        data.push(at + BLOCK..at + BLOCK + size);
        at += BLOCK + size.div_ceil(BLOCK) * BLOCK;
    }
    assert_eq!(
        at + 2 * BLOCK,
        tar.len(),
        "the entries and the two end blocks"
    );
    let changed = folder.path().join("changed.tar");
    let mut checked = 0;
    for index in (0..tar.len()).filter(|index| !data.iter().any(|range| range.contains(index))) {
        let mut bytes = tar.clone();
        bytes[index] ^= 1;
        std::fs::write(&changed, bytes).unwrap();
        assert!(read_entries(&changed).is_err(), "byte {index} changed");
        checked += 1;
    }
    let data_bytes: usize = files.iter().map(|(_, size)| size).sum();
    assert_eq!(checked, tar.len() - data_bytes);

    // The same mode in another octal form (`tar` reads 0o644 from both), its checksum made right.
    let mut bytes = tar.clone();
    let kev_header = data[2].start - BLOCK;
    let header = &mut bytes[kev_header..kev_header + BLOCK];
    assert_eq!(&header[100..108], b"0000644\0");
    put(header, 100, b"000644 \0");
    put_checksum(header);
    let reencoded = tar::Header::from_byte_slice(header);
    assert_eq!(reencoded.mode().unwrap(), 0o644);
    std::fs::write(&changed, bytes).unwrap();
    assert!(
        read_entries(&changed).is_err(),
        "the mode as 000644 and a space"
    );
}
