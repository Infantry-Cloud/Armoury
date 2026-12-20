//! A real, minimal OCI image for the registry stub: one uncompressed tar layer with an Alpine
//! `os-release` and an apk database of one package, so Syft finds exactly that package; the OCI
//! artifacts beyond images (Story 2.8); and the stub's answers to manifest and blob requests,
//! pushed ones included (Story 4.10).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::registry_stub::{Reply, errors, reply};

/// The one package of the image, as its apk database names it.
pub const PACKAGE: (&str, &str) = ("musl", "1.2.5-r0");
pub const MANIFEST_TYPE: &str = "application/vnd.oci.image.manifest.v1+json";
pub const INDEX_TYPE: &str = "application/vnd.oci.image.index.v1+json";
const IMAGE_CONFIG: &str = "application/vnd.oci.image.config.v1+json";
pub const HELM_CONFIG: &str = "application/vnd.cncf.helm.config.v1+json";
pub const SIGNATURE_LAYER: &str = "application/vnd.dev.cosign.simplesigning.v1+json";
pub const MODEL_CONFIG: &str = "application/vnd.docker.ai.model.config.v0.1+json";
/// The artifact type of a Sigstore bundle that cosign 3 attaches as a referrer (Story 4.10).
pub const BUNDLE_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
/// The model's name and version in its GGUF header, as Syft reports its package.
pub const MODEL: (&str, &str) = ("tinymodel", "1.0");

/// An image or OCI artifact: its manifest and its type, the manifest digest and its blobs (config
/// and layers) by digest.
pub struct Image {
    pub digest: String,
    pub manifest: Vec<u8>,
    pub content_type: &'static str,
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
        Self::manifest(
            (IMAGE_CONFIG, config),
            &[("application/vnd.oci.image.layer.v1.tar", layer)],
        )
    }

    /// A Helm chart: its config and a (not real) chart archive.
    pub fn helm_chart(name: &str) -> Self {
        let config = json!({ "name": name, "version": "1.0.0", "apiVersion": "v2" });
        let chart = format!("not a real chart: {name}").into_bytes();
        Self::manifest(
            (HELM_CONFIG, config.to_string().into_bytes()),
            &[("application/vnd.cncf.helm.chart.content.v1.tar+gzip", chart)],
        )
    }

    /// A cosign signature of `signed`: an image config and a simple-signing layer.
    pub fn signature(signed: &Self) -> Self {
        let payload = json!({ "critical": { "image": { "docker-manifest-digest": signed.digest },
            "type": "cosign container image signature" } });
        let config =
            json!({ "architecture": "", "os": "", "rootfs": { "type": "layers", "diff_ids": [] } });
        Self::manifest(
            (IMAGE_CONFIG, config.to_string().into_bytes()),
            &[(SIGNATURE_LAYER, payload.to_string().into_bytes())],
        )
    }

    /// A referrers index: every entry an artifact of `artifact_type`.
    pub fn referrers(artifact_type: &str, entries: &[&Self]) -> Self {
        let manifests: Vec<Value> = entries
            .iter()
            .map(|entry| {
                json!({ "mediaType": MANIFEST_TYPE, "digest": entry.digest,
                    "size": entry.manifest.len(), "artifactType": artifact_type })
            })
            .collect();
        let index = json!({ "schemaVersion": 2, "mediaType": INDEX_TYPE, "manifests": manifests });
        Self::document(index, INDEX_TYPE, BTreeMap::new())
    }

    /// A Docker AI model: its config and a GGUF v3 weight layer whose header names `MODEL`.
    pub fn model() -> Self {
        let (name, version) = MODEL;
        let gguf_string = |text: &str| {
            let mut bytes = (text.len() as u64).to_le_bytes().to_vec();
            bytes.extend_from_slice(text.as_bytes());
            bytes
        };
        let mut gguf = b"GGUF".to_vec();
        gguf.extend_from_slice(&3_u32.to_le_bytes());
        gguf.extend_from_slice(&0_u64.to_le_bytes());
        gguf.extend_from_slice(&2_u64.to_le_bytes());
        for (key, value) in [("general.name", name), ("general.version", version)] {
            gguf.extend(gguf_string(key));
            // GGUF value type 8: a string.
            gguf.extend_from_slice(&8_u32.to_le_bytes());
            gguf.extend(gguf_string(value));
        }
        let config = json!({ "config": { "format": "gguf" },
            "rootfs": { "type": "rootfs", "diff_ids": [sha256(&gguf)] } });
        Self::manifest(
            (MODEL_CONFIG, config.to_string().into_bytes()),
            &[("application/vnd.docker.ai.gguf.v3", gguf)],
        )
    }

    /// A manifest with exactly these bytes, as a real registry served it, and its blobs.
    pub fn raw(manifest: &[u8], content_type: &'static str, blobs: &[&[u8]]) -> Self {
        Self {
            digest: sha256(manifest),
            manifest: manifest.to_vec(),
            content_type,
            blobs: blobs
                .iter()
                .map(|blob| (sha256(blob), blob.to_vec()))
                .collect(),
        }
    }

    /// An OCI image manifest of `config` and `layers`, each (media type, bytes).
    fn manifest(config: (&str, Vec<u8>), layers: &[(&str, Vec<u8>)]) -> Self {
        let descriptor = |media_type: &str, bytes: &[u8]| json!({ "mediaType": media_type, "digest": sha256(bytes), "size": bytes.len() });
        let manifest = json!({
            "schemaVersion": 2,
            "mediaType": MANIFEST_TYPE,
            "config": descriptor(config.0, &config.1),
            "layers": layers.iter().map(|(kind, bytes)| descriptor(kind, bytes)).collect::<Vec<_>>(),
        });
        let mut blobs = BTreeMap::from([(sha256(&config.1), config.1)]);
        blobs.extend(
            layers
                .iter()
                .map(|(_, bytes)| (sha256(bytes), bytes.clone())),
        );
        Self::document(manifest, MANIFEST_TYPE, blobs)
    }

    fn document(
        manifest: Value,
        content_type: &'static str,
        blobs: BTreeMap<String, Vec<u8>>,
    ) -> Self {
        let manifest = manifest.to_string().into_bytes();
        Self {
            digest: sha256(&manifest),
            manifest,
            content_type,
            blobs,
        }
    }
}

/// The real images and artifacts a registry stub serves: manifests (with their type) and blobs by
/// digest.
#[derive(Default)]
pub struct Served {
    manifests: BTreeMap<String, (Vec<u8>, String)>,
    blobs: BTreeMap<String, Vec<u8>>,
}

impl Served {
    pub fn add(&mut self, image: &Image) {
        self.manifests.insert(
            image.digest.clone(),
            (image.manifest.clone(), image.content_type.to_owned()),
        );
        self.blobs.extend(image.blobs.clone());
    }

    /// A manifest that a client pushed (`registry_push`); gives its digest.
    pub(super) fn pushed_manifest(&mut self, manifest: Vec<u8>, content_type: &str) -> String {
        let digest = sha256(&manifest);
        self.manifests
            .insert(digest.clone(), (manifest, content_type.to_owned()));
        digest
    }

    /// A blob that a client pushed; gives its digest.
    pub(super) fn pushed_blob(&mut self, blob: Vec<u8>) -> String {
        let digest = sha256(&blob);
        self.blobs.insert(digest.clone(), blob);
        digest
    }

    /// The answer to a blob or manifest request (`rest` is the path after `/v2/`), with the
    /// repositories' tags as (tag, digest); None for any other request. Any added manifest is
    /// served by its digest; a tagged digest without one answers `{}`.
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
            Some(_) if self.manifests.contains_key(reference) => Some(reference.to_owned()),
            Some(_) => tags
                .filter(|tags| tags.iter().any(|(_, digest)| digest == reference))
                .map(|_| reference.to_owned()),
            None => tags
                .and_then(|tags| tags.iter().find(|(name, _)| name == reference))
                .map(|(_, digest)| digest.clone()),
        };
        Some(match digest {
            Some(digest) => match self.manifests.get(&digest) {
                Some((manifest, content_type)) => Reply {
                    status: "200 OK",
                    headers: vec![
                        ("Docker-Content-Digest", digest.clone()),
                        ("Content-Type", content_type.clone()),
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
