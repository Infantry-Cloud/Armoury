//! A real, minimal OCI image for the registry stub: one uncompressed tar layer with an Alpine
//! `os-release` and an apk database of one package, so Syft finds exactly that package; and the
//! stub's answers to its manifest and blob requests.

use std::collections::BTreeMap;

use serde_json::json;
use sha2::{Digest, Sha256};

use super::registry_stub::{Reply, errors, reply};

/// The one package of the image, as its apk database names it.
pub const PACKAGE: (&str, &str) = ("musl", "1.2.5-r0");
pub const MANIFEST_TYPE: &str = "application/vnd.oci.image.manifest.v1+json";

/// An image: its manifest, the manifest digest and its blobs (config and layer) by digest.
pub struct Image {
    pub digest: String,
    pub manifest: Vec<u8>,
    pub blobs: BTreeMap<String, Vec<u8>>,
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

impl Image {
    /// The image; `marker` goes into `os-release`, so each call can give a distinct digest.
    pub fn alpine(marker: &str) -> Self {
        let (name, version) = PACKAGE;
        let os_release = format!(
            "NAME=\"Alpine Linux\"\nID=alpine\nVERSION_ID=3.21.0\nPRETTY_NAME=\"Alpine Linux v3.21 {marker}\"\n"
        );
        let installed = format!(
            "P:{name}\nV:{version}\nA:x86_64\nT:the musl c library (libc) implementation\nL:MIT\no:{name}\n\n"
        );
        let layer = tar(&[
            ("etc/", None),
            ("etc/os-release", Some(os_release.as_bytes())),
            ("lib/", None),
            ("lib/apk/", None),
            ("lib/apk/db/", None),
            ("lib/apk/db/installed", Some(installed.as_bytes())),
        ]);
        let layer_digest = sha256(&layer);
        let config = json!({
            "architecture": "amd64",
            "os": "linux",
            "config": {},
            "rootfs": { "type": "layers", "diff_ids": [layer_digest] },
        })
        .to_string()
        .into_bytes();
        let config_digest = sha256(&config);
        let manifest = json!({
            "schemaVersion": 2,
            "mediaType": MANIFEST_TYPE,
            "config": {
                "mediaType": "application/vnd.oci.image.config.v1+json",
                "digest": config_digest,
                "size": config.len(),
            },
            "layers": [{
                "mediaType": "application/vnd.oci.image.layer.v1.tar",
                "digest": layer_digest,
                "size": layer.len(),
            }],
        })
        .to_string()
        .into_bytes();
        Self {
            digest: sha256(&manifest),
            manifest,
            blobs: BTreeMap::from([(config_digest, config), (layer_digest, layer)]),
        }
    }
}

/// The real images a registry stub serves: manifests and blobs by digest.
#[derive(Default)]
pub struct Served {
    manifests: BTreeMap<String, Vec<u8>>,
    blobs: BTreeMap<String, Vec<u8>>,
}

impl Served {
    pub fn add(&mut self, image: &Image) {
        self.manifests
            .insert(image.digest.clone(), image.manifest.clone());
        self.blobs.extend(image.blobs.clone());
    }

    /// The answer to a blob or manifest request (`rest` is the path after `/v2/`), with the
    /// repositories' tags as (tag, digest); None for any other request.
    pub(super) fn answer(
        &self,
        rest: &str,
        tags: &BTreeMap<String, Vec<(String, String)>>,
    ) -> Option<Reply> {
        if let Some((_, digest)) = rest.split_once("/blobs/") {
            return Some(match self.blobs.get(digest) {
                Some(blob) => Reply {
                    status: "200 OK",
                    headers: vec![("Content-Type", "application/octet-stream".to_owned())],
                    body: blob.clone(),
                },
                None => reply("404 Not Found", errors("BLOB_UNKNOWN")),
            });
        }
        let (repository, reference) = rest.split_once("/manifests/")?;
        let tags = tags.get(repository);
        let digest = match reference.strip_prefix("sha256:") {
            Some(_) => tags
                .filter(|tags| tags.iter().any(|(_, digest)| digest == reference))
                .map(|_| reference.to_owned()),
            None => tags
                .and_then(|tags| tags.iter().find(|(name, _)| name == reference))
                .map(|(_, digest)| digest.clone()),
        };
        Some(match digest {
            Some(digest) => match self.manifests.get(&digest) {
                Some(manifest) => Reply {
                    status: "200 OK",
                    headers: vec![
                        ("Docker-Content-Digest", digest.clone()),
                        ("Content-Type", MANIFEST_TYPE.to_owned()),
                    ],
                    body: manifest.clone(),
                },
                None => Reply {
                    status: "200 OK",
                    headers: vec![("Docker-Content-Digest", digest)],
                    body: b"{}".to_vec(),
                },
            },
            None => reply("404 Not Found", errors("MANIFEST_UNKNOWN")),
        })
    }
}

/// A ustar archive: a folder entry has no content, a file entry has its bytes.
fn tar(entries: &[(&str, Option<&[u8]>)]) -> Vec<u8> {
    let mut archive = Vec::new();
    for (path, content) in entries {
        let body = content.unwrap_or_default();
        let mut header = [0_u8; 512];
        let mut field =
            |at: usize, value: &[u8]| header[at..at + value.len()].copy_from_slice(value);
        field(0, path.as_bytes());
        field(
            100,
            if content.is_some() {
                b"0000644\0"
            } else {
                b"0000755\0"
            },
        );
        field(108, b"0000000\0");
        field(116, b"0000000\0");
        field(124, format!("{:011o}\0", body.len()).as_bytes());
        field(136, b"00000000000\0");
        field(148, b"        ");
        field(156, if content.is_some() { b"0" } else { b"5" });
        field(257, b"ustar\0");
        field(263, b"00");
        let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        archive.extend_from_slice(&header);
        archive.extend_from_slice(body);
        archive.resize(archive.len().div_ceil(512) * 512, 0);
    }
    archive.resize(archive.len() + 1024, 0);
    archive
}
