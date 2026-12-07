//! What an OCI manifest is: the media type that names the artifact, and whether it is an image.

use serde::Deserialize;

/// The manifest types that enumeration accepts on its `GET` by digest.
pub const ACCEPTED: [&str; 4] = [
    OCI_MANIFEST,
    OCI_INDEX,
    "application/vnd.docker.distribution.manifest.v2+json",
    DOCKER_LIST,
];

const OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const OCI_INDEX: &str = "application/vnd.oci.image.index.v1+json";
const DOCKER_LIST: &str = "application/vnd.docker.distribution.manifest.list.v2+json";
const IMAGE_CONFIGS: [&str; 2] = [
    "application/vnd.oci.image.config.v1+json",
    "application/vnd.docker.container.image.v1+json",
];
const IMAGE_LAYER_PREFIXES: [&str; 2] = [
    "application/vnd.oci.image.layer.",
    "application/vnd.docker.image.rootfs.",
];
/// RFC 6838 caps a media type at 127 + 1 + 127 characters; a longer value is no media type.
const MEDIA_TYPE_LIMIT: usize = 255;

/// The fields of an image manifest or index that classification reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    media_type: Option<String>,
    artifact_type: Option<String>,
    config: Option<Typed>,
    // NOTE: Option, not a default: Go clients write a nil slice as `null`.
    layers: Option<Vec<Typed>>,
    manifests: Option<Vec<Entry>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Typed {
    media_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    artifact_type: Option<String>,
}

/// The artifact's media type from its manifest body; None for a body that is neither an image
/// manifest nor an index, or does not parse.
pub fn classify(body: &[u8]) -> Option<String> {
    let manifest: Manifest = serde_json::from_slice(body).ok()?;
    let artifact_type = usable(manifest.artifact_type);
    if let Some(config) = manifest.config {
        let config_type = usable(config.media_type);
        return artifact_type
            .or_else(|| config_type.clone().filter(|kind| !is_image_config(kind)))
            .or_else(|| {
                manifest
                    .layers
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|layer| usable(layer.media_type))
                    .find(|kind| !is_image_layer(kind))
            })
            .or(config_type);
    }
    let entries = manifest.manifests?;
    // Every entry typed is a referrers index: it is what its entries are.
    let referrers = entries
        .into_iter()
        .map(|entry| usable(entry.artifact_type))
        .collect::<Option<Vec<String>>>()
        .and_then(|types| types.into_iter().next());
    artifact_type
        .or(referrers)
        .or(usable(manifest.media_type))
        .or_else(|| Some(OCI_INDEX.to_owned()))
}

/// A registry-given type that can be stored: an empty, NUL-holding or over-long one counts as absent.
fn usable(kind: Option<String>) -> Option<String> {
    kind.filter(|kind| !kind.is_empty() && !kind.contains('\0') && kind.len() <= MEDIA_TYPE_LIMIT)
}

/// An image config type, the OCI index or the Docker manifest list.
pub fn is_image(media_type: &str) -> bool {
    is_image_config(media_type) || media_type == OCI_INDEX || media_type == DOCKER_LIST
}

fn is_image_config(media_type: &str) -> bool {
    IMAGE_CONFIGS.contains(&media_type)
}

fn is_image_layer(media_type: &str) -> bool {
    IMAGE_LAYER_PREFIXES
        .iter()
        .any(|prefix| media_type.starts_with(prefix))
}

#[cfg(test)]
mod tests;
