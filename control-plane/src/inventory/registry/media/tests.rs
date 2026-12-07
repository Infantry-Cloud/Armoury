//! Classification of manifests: images, indexes, Docker v2 forms and the artifacts beyond them.

use serde_json::{Value, json};

use super::*;

// NOTE: literals, not the module's constants, so a typo there fails the table.
const MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const INDEX: &str = "application/vnd.oci.image.index.v1+json";
const LIST: &str = "application/vnd.docker.distribution.manifest.list.v2+json";
const OCI_CONFIG: &str = "application/vnd.oci.image.config.v1+json";
const OCI_LAYER: &str = "application/vnd.oci.image.layer.v1.tar+gzip";
const HELM_CONFIG: &str = "application/vnd.cncf.helm.config.v1+json";
const SIGNATURE: &str = "application/vnd.dev.cosign.simplesigning.v1+json";
const MODEL_CONFIG: &str = "application/vnd.docker.ai.model.config.v0.1+json";

fn image(artifact_type: Option<&str>, config: &str, layers: &[&str]) -> Value {
    let mut manifest = json!({
        "schemaVersion": 2,
        "mediaType": MANIFEST,
        "config": { "mediaType": config, "digest": "sha256:0", "size": 2 },
        "layers": layers.iter().map(|kind| json!({ "mediaType": kind })).collect::<Vec<_>>(),
    });
    if let Some(artifact_type) = artifact_type {
        manifest["artifactType"] = json!(artifact_type);
    }
    manifest
}

fn index(media_type: Option<&str>, entries: &[Option<&str>]) -> Value {
    let manifests: Vec<Value> = entries
        .iter()
        .map(|artifact_type| match artifact_type {
            Some(kind) => json!({ "mediaType": MANIFEST, "artifactType": kind }),
            None => json!({ "mediaType": MANIFEST, "platform": { "os": "linux", "architecture": "amd64" } }),
        })
        .collect();
    let mut index = json!({ "schemaVersion": 2, "manifests": manifests });
    if let Some(media_type) = media_type {
        index["mediaType"] = json!(media_type);
    }
    index
}

fn classified(manifest: &Value) -> Option<String> {
    classify(manifest.to_string().as_bytes())
}

#[test]
fn each_manifest_form_gets_its_media_type() {
    let docker_layer = "application/vnd.docker.image.rootfs.diff.tar.gzip";
    let docker_config = "application/vnd.docker.container.image.v1+json";
    let attestation = "application/vnd.dsse.envelope.v1+json";
    let sbom = "application/spdx+json";
    let cases: [(&str, Value, Option<&str>, bool); 13] = [
        (
            "an OCI image",
            image(None, OCI_CONFIG, &[OCI_LAYER]),
            Some(OCI_CONFIG),
            true,
        ),
        (
            "a Docker v2 image",
            json!({ "schemaVersion": 2,
                "mediaType": "application/vnd.docker.distribution.manifest.v2+json",
                "config": { "mediaType": docker_config },
                "layers": [{ "mediaType": docker_layer },
                    { "mediaType": "application/vnd.docker.image.rootfs.foreign.diff.tar.gzip" }] }),
            Some(docker_config),
            true,
        ),
        (
            "a multi-arch OCI index",
            index(Some(INDEX), &[None, None]),
            Some(INDEX),
            true,
        ),
        (
            "an index without a media type",
            index(None, &[None]),
            Some(INDEX),
            true,
        ),
        (
            "a Docker manifest list",
            index(Some(LIST), &[None]),
            Some(LIST),
            true,
        ),
        (
            "a Helm chart",
            image(
                None,
                HELM_CONFIG,
                &["application/vnd.cncf.helm.chart.content.v1.tar+gzip"],
            ),
            Some(HELM_CONFIG),
            false,
        ),
        (
            "a cosign signature",
            image(None, OCI_CONFIG, &[SIGNATURE]),
            Some(SIGNATURE),
            false,
        ),
        (
            "a cosign attestation",
            image(None, OCI_CONFIG, &[attestation]),
            Some(attestation),
            false,
        ),
        (
            "an AI model",
            image(None, MODEL_CONFIG, &["application/vnd.docker.ai.gguf.v3"]),
            Some(MODEL_CONFIG),
            false,
        ),
        (
            "an artifactType wins",
            image(
                Some(sbom),
                "application/vnd.oci.empty.v1+json",
                &[OCI_LAYER],
            ),
            Some(sbom),
            false,
        ),
        (
            "a referrers index",
            index(Some(INDEX), &[Some(sbom), Some(SIGNATURE)]),
            Some(sbom),
            false,
        ),
        (
            "an index with some typed entries",
            index(Some(INDEX), &[Some(sbom), None]),
            Some(INDEX),
            true,
        ),
        (
            "an index's own artifactType",
            {
                let mut typed = index(Some(INDEX), &[None]);
                typed["artifactType"] = json!(sbom);
                typed
            },
            Some(sbom),
            false,
        ),
    ];
    for (case, manifest, expected, image) in cases {
        let found = classified(&manifest);
        assert_eq!(found.as_deref(), expected, "{case}");
        assert_eq!(found.as_deref().is_some_and(is_image), image, "{case}");
    }
}

#[test]
fn a_body_that_is_no_manifest_has_no_media_type() {
    for body in [
        &b"{}"[..],
        b"not json",
        b"[]",
        br#"{"schemaVersion":1,"fsLayers":[]}"#,
    ] {
        assert_eq!(classify(body), None, "{}", String::from_utf8_lossy(body));
    }
}

#[test]
fn a_type_that_cannot_be_stored_counts_as_absent() {
    for unusable in [String::new(), "a\0b".to_owned(), "x".repeat(256)] {
        let typed = image(Some(&unusable), HELM_CONFIG, &[OCI_LAYER]);
        assert_eq!(
            classified(&typed).as_deref(),
            Some(HELM_CONFIG),
            "{unusable:?}"
        );
        let config = image(None, &unusable, &[OCI_LAYER]);
        assert_eq!(classified(&config), None, "config {unusable:?}");
    }
    // A Go client's nil slice: `"layers": null` still classifies.
    let mut nil_layers = image(None, OCI_CONFIG, &[]);
    nil_layers["layers"] = Value::Null;
    assert_eq!(classified(&nil_layers).as_deref(), Some(OCI_CONFIG));
}
