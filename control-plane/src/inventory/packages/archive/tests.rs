//! Archive tests: a path or link out refuses the archive and creates nothing, a wrong checksum is
//! refused, a lock file in the package root drops the caveat, and the limits refuse in time.

use std::io::Write;

use armoury_httpapi::models::{AuthType, ConnectionKind, DiscoveryMode};
use axum::{Router, routing::get};

use super::*;
use crate::{
    inventory::{Credentials, Error, Target, packages::Feed, stub_server::serve},
    tools::RunFolder,
};

fn folder() -> RunFolder {
    RunFolder::create(&std::env::temp_dir(), "armoury-archive-test-").unwrap()
}

/// A tar.gz of `(path, content)` files and `(path, target)` symlinks; paths are written raw, so
/// an archive may hold what the tar crate's own builder refuses.
fn tar_gz(files: &[(&str, &str)], links: &[(&str, &str)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let raw = |header: &mut tar::Header, path: &str| {
        let name = &mut header.as_old_mut().name;
        name.fill(0);
        name[..path.len()].copy_from_slice(path.as_bytes());
    };
    for (path, content) in files {
        let mut header = tar::Header::new_gnu();
        raw(&mut header, path);
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append(&header, content.as_bytes()).unwrap();
    }
    for (path, target) in links {
        let mut header = tar::Header::new_gnu();
        raw(&mut header, path);
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_link_name(target).unwrap();
        header.set_size(0);
        header.set_cksum();
        builder.append(&header, std::io::empty()).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn zip_of(files: &[(&str, &str)], links: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, content) in files {
        writer.start_file(*path, options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    for (path, target) in links {
        writer.add_symlink(*path, *target, options).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Unpacks `bytes` in a fresh folder; gives the result and the folder (removed on drop).
fn unpacked(bytes: &[u8], format: Format) -> (Result<(), String>, RunFolder) {
    unpacked_within(bytes, format, &Limits::PRODUCTION)
}

fn unpacked_within(
    bytes: &[u8],
    format: Format,
    limits: &Limits,
) -> (Result<(), String>, RunFolder) {
    let folder = folder();
    let archive = folder.path().join("archive");
    std::fs::write(&archive, bytes).unwrap();
    let stop = AtomicBool::new(false);
    let result = unpack(
        &archive,
        format,
        &folder.path().join("source"),
        limits,
        &stop,
    );
    (result, folder)
}

/// Every symlink under `folder`, at any depth.
fn links_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(next).into_iter().flatten().flatten() {
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                found.push(entry.path());
            } else if kind.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    found
}

#[test]
fn traversal_is_refused() {
    for path in ["../evil", "package/../../evil", "/etc/evil"] {
        let bytes = tar_gz(&[("package/package.json", "{}"), (path, "x")], &[]);
        let (result, folder) = unpacked(&bytes, Format::TarGz);
        let refusal = result.expect_err(path);
        assert!(refusal.contains("leaves the folder"), "{refusal}");
        assert!(!folder.path().join("evil").exists());
        let (result, folder) = unpacked(&zip_of(&[(path, "x")], &[]), Format::Zip);
        let refusal = result.expect_err(path);
        assert!(refusal.contains("leaves the folder"), "zip {refusal}");
        assert!(!folder.path().join("evil").exists(), "zip {path}");
    }
}

#[test]
fn a_link_out_is_refused_and_none_is_created() {
    for target in ["../../outside", "/etc/passwd"] {
        let bytes = tar_gz(&[("package/a.js", "1")], &[("package/link", target)]);
        let (result, folder) = unpacked(&bytes, Format::TarGz);
        let refusal = result.expect_err(target);
        assert!(refusal.contains("leaves the folder"), "{refusal}");
        assert!(links_under(folder.path()).is_empty());
        let (result, folder) = unpacked(&zip_of(&[], &[("w/link", target)]), Format::Zip);
        let refusal = result.expect_err(target);
        assert!(refusal.contains("leaves the folder"), "zip {refusal}");
        assert!(links_under(folder.path()).is_empty());
    }
    // A link inside the folder is accepted, and still not created.
    let inside = tar_gz(&[("package/a.js", "1")], &[("package/lib/link", "../a.js")]);
    let (result, folder) = unpacked(&inside, Format::TarGz);
    assert_eq!(result, Ok(()));
    assert!(folder.path().join("source/package/a.js").is_file());
    assert!(links_under(folder.path()).is_empty());
    let (result, folder) = unpacked(
        &zip_of(&[("a.py", "1")], &[("b/l", "../a.py")]),
        Format::Zip,
    );
    assert_eq!(result, Ok(()));
    assert!(links_under(folder.path()).is_empty());
}

#[test]
fn a_lock_file_drops_the_caveat() {
    let without = tar_gz(&[("package/package.json", "{}")], &[]);
    let (result, folder) = unpacked(&without, Format::TarGz);
    assert_eq!(result, Ok(()));
    assert_eq!(caveats(&folder.path().join("source")), [NO_LOCK_FILE]);
    let with = tar_gz(
        &[
            ("package/package.json", "{}"),
            ("package/package-lock.json", "{}"),
        ],
        &[],
    );
    let (result, folder) = unpacked(&with, Format::TarGz);
    assert_eq!(result, Ok(()));
    assert!(caveats(&folder.path().join("source")).is_empty());
    // A wheel has no single top folder: its root is the archive root.
    let wheel = zip_of(
        &[
            ("six.py", ""),
            ("six-1.0.dist-info/METADATA", ""),
            ("uv.lock", ""),
        ],
        &[],
    );
    let (result, folder) = unpacked(&wheel, Format::Zip);
    assert_eq!(result, Ok(()));
    assert!(caveats(&folder.path().join("source")).is_empty());
    // A lock file deeper down pins nothing of the package itself.
    let nested = tar_gz(
        &[
            ("package/package.json", "{}"),
            ("package/test/yarn.lock", ""),
        ],
        &[],
    );
    let (_, folder) = unpacked(&nested, Format::TarGz);
    assert_eq!(caveats(&folder.path().join("source")), [NO_LOCK_FILE]);
    // A Go zip's root is the end of `<host>/<path>@<version>/`; `go.mod` and `Cargo.lock` count.
    let module = zip_of(
        &[
            ("example.com/app@v1.0.0/go.mod", "module example.com/app\n"),
            ("example.com/app@v1.0.0/main.go", ""),
        ],
        &[],
    );
    let (result, folder) = unpacked(&module, Format::Zip);
    assert_eq!(result, Ok(()));
    let source = folder.path().join("source");
    assert_eq!(package_root(&source), source.join("example.com/app@v1.0.0"));
    assert!(caveats(&source).is_empty());
    let krate = tar_gz(
        &[("app-1.0.0/Cargo.toml", ""), ("app-1.0.0/Cargo.lock", "")],
        &[],
    );
    let (_, folder) = unpacked(&krate, Format::TarGz);
    assert!(caveats(&folder.path().join("source")).is_empty());
    let (result, _) = unpacked(&krate, Format::Jar);
    assert!(result.is_err(), "a JAR is never unpacked");
}

/// An anonymous npm feed at `base`.
fn feed_at(base: &reqwest::Url) -> Feed {
    let target = Target {
        kind: ConnectionKind::Npm,
        url: base.clone(),
        auth_type: AuthType::Anonymous,
        mode: DiscoveryMode::RepositoryList,
        provider: None,
        repositories: vec!["a".to_owned()],
    };
    Feed::new(&target, &Credentials::default(), reqwest::Client::new())
}

fn hex_digest(algorithm: &'static aws_lc_rs::digest::Algorithm, body: &[u8]) -> String {
    hex::encode(aws_lc_rs::digest::digest(algorithm, body))
}

#[tokio::test]
async fn a_wrong_checksum_is_refused() {
    let body = tar_gz(&[("package/package.json", "{}")], &[]);
    let served = body.clone();
    let base = serve(Router::new().route("/a.tgz", get(move || async move { served }))).await;
    let feed = feed_at(&base);
    let folder = folder();
    let into = folder.path().join("archive");
    let url = base.join("/a.tgz").unwrap();
    let limit = Limits::PRODUCTION.download;
    let right = format!("sha512:{}", hex_digest(&aws_lc_rs::digest::SHA512, &body));
    feed.download(url.clone(), &right, &into, limit)
        .await
        .unwrap();
    let sha1 = hex_digest(&aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY, &body);
    feed.download(url.clone(), &format!("sha1:{sha1}"), &into, limit)
        .await
        .unwrap();
    // Cargo's `cksum` and a measured Go zip are sha256.
    let sha256 = hex_digest(&aws_lc_rs::digest::SHA256, &body);
    feed.download(url.clone(), &format!("sha256:{sha256}"), &into, limit)
        .await
        .unwrap();
    for wrong in [
        format!("sha512:{}", "0".repeat(128)),
        format!("sha1:{}", "0".repeat(40)),
        format!("sha256:{}", "0".repeat(64)),
    ] {
        match feed.download(url.clone(), &wrong, &into, limit).await {
            Err(Error::Archive(refusal)) => {
                assert!(refusal.contains("does not match"), "{refusal}");
            }
            other => panic!("{wrong} not refused: {other:?}"),
        }
    }
}

mod limits;
