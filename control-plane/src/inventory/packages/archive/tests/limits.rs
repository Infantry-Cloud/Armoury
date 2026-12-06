//! Archive limit tests: an over-limit download, too many entries or bytes, a skipped or extension
//! entry over its limit, and a stopped unpack, each refused with its reason.

use super::*;

#[tokio::test]
async fn a_download_over_its_limit_is_refused() {
    let body = vec![b'x'; 100];
    let digest = format!("sha256:{}", hex_digest(&aws_lc_rs::digest::SHA256, &body));
    let base = serve(Router::new().route("/a.tgz", get(move || async move { body }))).await;
    let folder = folder();
    let url = base.join("/a.tgz").unwrap();
    let into = folder.path().join("archive");
    match feed_at(&base).download(url, &digest, &into, 99).await {
        Err(Error::Archive(refusal)) => {
            assert_eq!(refusal, "it is larger than 99 bytes");
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// Limits of a few entries and bytes.
fn tiny(entries: usize, unpacked: u64) -> Limits {
    Limits {
        download: 1 << 20,
        unpacked,
        entries,
    }
}

#[test]
fn too_many_entries_or_bytes_are_refused_before_anything_is_written() {
    let three = [
        ("p/a", "0123456789"),
        ("p/b", "0123456789"),
        ("p/c", "0123456789"),
    ];
    let many = tiny(2, 1 << 20);
    let (result, folder) = unpacked_within(&tar_gz(&three, &[]), Format::TarGz, &many);
    assert_eq!(
        result,
        Err("the archive has more than 2 entries".to_owned())
    );
    assert!(!folder.path().join("source").exists(), "nothing is written");
    let (result, _) = unpacked_within(&zip_of(&three, &[]), Format::Zip, &many);
    assert_eq!(
        result,
        Err("the archive has more than 2 entries".to_owned())
    );
    // Each file is within the limit; together they are not.
    let large = tiny(10, 25);
    let (result, folder) = unpacked_within(&tar_gz(&three, &[]), Format::TarGz, &large);
    assert_eq!(
        result,
        Err("the archive unpacks to more than 25 bytes".to_owned())
    );
    assert!(!folder.path().join("source").exists(), "nothing is written");
    let (result, _) = unpacked_within(&zip_of(&three, &[]), Format::Zip, &large);
    assert_eq!(
        result,
        Err("the archive unpacks to more than 25 bytes".to_owned())
    );
}

/// A tar.gz of one entry of `kind` with `size` bytes of content.
fn tar_entry(kind: tar::EntryType, size: usize) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let mut header = tar::Header::new_gnu();
    header.set_path("p/entry").unwrap();
    header.set_entry_type(kind);
    header.set_size(size as u64);
    header.set_cksum();
    builder
        .append(&header, vec![b'a'; size].as_slice())
        .unwrap();
    builder.into_inner().unwrap().finish().unwrap()
}

#[test]
fn a_skipped_or_extension_entry_counts_against_the_limits() {
    let fifo = tar_entry(tar::EntryType::Fifo, 100);
    let (result, folder) = unpacked_within(&fifo, Format::TarGz, &tiny(10, 50));
    assert_eq!(
        result,
        Err("the archive unpacks to more than 50 bytes".to_owned())
    );
    assert!(!folder.path().join("source").exists());
    for kind in [tar::EntryType::GNULongName, tar::EntryType::XHeader] {
        let extension = tar_entry(kind, (64 << 10) + 1);
        let (result, _) = unpacked(&extension, Format::TarGz);
        assert_eq!(
            result,
            Err("the archive has an extension entry larger than 64 KiB".to_owned()),
            "{kind:?}"
        );
    }
}

#[test]
fn a_stopped_unpack_ends() {
    let folder = folder();
    let archive = folder.path().join("archive");
    std::fs::write(&archive, tar_gz(&[("p/a", "1")], &[])).unwrap();
    let stop = AtomicBool::new(true);
    let into = folder.path().join("source");
    let result = unpack(&archive, Format::TarGz, &into, &Limits::PRODUCTION, &stop);
    assert_eq!(result, Err("unpacking was stopped".to_owned()));
}
