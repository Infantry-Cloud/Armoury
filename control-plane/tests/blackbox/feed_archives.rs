//! Real, minimal package archives for the feed stubs: an npm tarball, a PyPI wheel and an sdist, a
//! Maven JAR and POM, a `.crate` and a Go module zip, each with the metadata Syft reads, and their
//! feed checksums.

use std::io::Write;

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256, Sha512};

use super::TestResult;

/// `(path, content)` files as a tar.gz.
pub fn tar_gz(files: &[(String, String)]) -> TestResult<Vec<u8>> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (path, content) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, path, content.as_bytes())?;
    }
    Ok(builder.into_inner()?.finish()?)
}

pub fn zip_of(files: &[(String, String)]) -> TestResult<Vec<u8>> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, content) in files {
        writer.start_file(path.as_str(), options)?;
        writer.write_all(content.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

/// An npm tarball (`package/package.json`), without a lock file.
pub fn npm_tarball(name: &str, version: &str) -> TestResult<Vec<u8>> {
    let manifest = serde_json::json!({ "name": name, "version": version, "main": "index.js" });
    tar_gz(&[
        ("package/package.json".to_owned(), manifest.to_string()),
        (
            "package/index.js".to_owned(),
            "module.exports = 1;\n".to_owned(),
        ),
    ])
}

fn metadata(project: &str, version: &str) -> String {
    format!("Metadata-Version: 2.1\nName: {project}\nVersion: {version}\nSummary: A stub.\n")
}

/// A wheel (`<project>-<version>-py3-none-any.whl`) with its `dist-info`.
pub fn wheel(project: &str, version: &str) -> TestResult<(String, Vec<u8>)> {
    let info = format!("{project}-{version}.dist-info");
    let files = [
        (format!("{project}/__init__.py"), String::new()),
        (format!("{info}/METADATA"), metadata(project, version)),
        (
            format!("{info}/WHEEL"),
            "Wheel-Version: 1.0\nGenerator: stub\nRoot-Is-Purelib: true\nTag: py3-none-any\n"
                .to_owned(),
        ),
        (
            format!("{info}/RECORD"),
            format!(
                "{project}/__init__.py,,\n{info}/METADATA,,\n{info}/WHEEL,,\n{info}/RECORD,,\n"
            ),
        ),
    ];
    Ok((
        format!("{project}-{version}-py3-none-any.whl"),
        zip_of(&files)?,
    ))
}

/// A setuptools sdist (`<project>-<version>.tar.gz`) with its `PKG-INFO`, also in `egg-info`.
/// NOTE: Syft 1.57.2 reads only the `egg-info` copy; a root `PKG-INFO` alone gives no package.
pub fn sdist(project: &str, version: &str) -> TestResult<(String, Vec<u8>)> {
    let root = format!("{project}-{version}");
    let files = [
        (format!("{root}/PKG-INFO"), metadata(project, version)),
        (
            format!("{root}/{project}.egg-info/PKG-INFO"),
            metadata(project, version),
        ),
        (
            format!("{root}/setup.py"),
            "from setuptools import setup\nsetup()\n".to_owned(),
        ),
    ];
    Ok((format!("{root}.tar.gz"), tar_gz(&files)?))
}

/// A Maven JAR with its manifest and `pom.properties`, as Maven builds it.
pub fn jar(group: &str, artifact: &str, version: &str) -> TestResult<Vec<u8>> {
    zip_of(&[
        (
            "META-INF/MANIFEST.MF".to_owned(),
            format!("Manifest-Version: 1.0\nImplementation-Version: {version}\n"),
        ),
        (
            format!("META-INF/maven/{group}/{artifact}/pom.properties"),
            format!("groupId={group}\nartifactId={artifact}\nversion={version}\n"),
        ),
    ])
}

/// A POM-only version's `pom.xml` (a BOM).
pub fn pom(group: &str, artifact: &str, version: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\"><modelVersion>4.0.0</modelVersion>\
         <groupId>{group}</groupId><artifactId>{artifact}</artifactId><version>{version}</version>\
         <packaging>pom</packaging></project>\n"
    )
    .into_bytes()
}

/// A `.crate` (`<name>-<version>/Cargo.toml`), with a `Cargo.lock` of the crate and `locked`
/// crates.io dependencies when `locked` is Some.
pub fn crate_file(
    name: &str,
    version: &str,
    locked: Option<&[(&str, &str)]>,
) -> TestResult<Vec<u8>> {
    let root = format!("{name}-{version}");
    let mut files = vec![(
        format!("{root}/Cargo.toml"),
        format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n"),
    )];
    if let Some(locked) = locked {
        let mut lock =
            format!("version = 3\n\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n");
        for (dependency, pinned) in locked {
            lock.push_str(&format!(
                "\n[[package]]\nname = \"{dependency}\"\nversion = \"{pinned}\"\n\
                 source = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
            ));
        }
        files.push((format!("{root}/Cargo.lock"), lock));
    }
    tar_gz(&files)
}

/// A Go module zip (`<module>@<version>/go.mod` and `main.go`) that requires `requires`.
pub fn go_zip(module: &str, version: &str, requires: &[(&str, &str)]) -> TestResult<Vec<u8>> {
    let root = format!("{module}@{version}");
    let mut go_mod = format!("module {module}\n\ngo 1.16\n");
    for (path, pinned) in requires {
        go_mod.push_str(&format!("\nrequire {path} {pinned}\n"));
    }
    zip_of(&[
        (format!("{root}/go.mod"), go_mod),
        (
            format!("{root}/main.go"),
            "package main\n\nfunc main() {}\n".to_owned(),
        ),
    ])
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(aws_lc_rs::digest::digest(
        &aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY,
        bytes,
    ))
}

pub fn sha512_hex(bytes: &[u8]) -> String {
    hex::encode(Sha512::digest(bytes))
}

/// npm's `integrity` of a tarball.
pub fn integrity(bytes: &[u8]) -> String {
    format!("sha512-{}", STANDARD.encode(Sha512::digest(bytes)))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
