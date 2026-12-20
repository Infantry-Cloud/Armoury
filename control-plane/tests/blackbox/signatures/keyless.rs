//! Story 4.10 keyless fixture: `ghcr.io/stefanprodan/podinfo:7.0.0`, a public image that its
//! release workflow signed keyless on 2026-12-07 (Fulcio certificate, Rekor entry, embedded SCT).
//! `tests/fixtures/signatures/podinfo-7.0.0/` holds the registry's own bytes: the image index and
//! the Sigstore bundle with its manifest; no layer of the image is needed to verify the signature.

use super::super::{
    TestResult,
    registry_image::{BUNDLE_TYPE, INDEX_TYPE, Image, MANIFEST_TYPE},
    registry_stub::RegistryStub,
};

/// The OIDC issuer in the signing certificate.
pub const ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The certificate subject: the workflow that signed the release.
pub const SUBJECT: &str =
    "https://github.com/stefanprodan/podinfo/.github/workflows/release.yml@refs/tags/7.0.0";
pub const REPOSITORY: &str = "stefanprodan/podinfo";
pub const TAG: &str = "7.0.0";

const INDEX: &[u8] = include_bytes!("../../fixtures/signatures/podinfo-7.0.0/index.json");
const BUNDLE_MANIFEST: &[u8] =
    include_bytes!("../../fixtures/signatures/podinfo-7.0.0/bundle-manifest.json");
const BUNDLE: &[u8] =
    include_bytes!("../../fixtures/signatures/podinfo-7.0.0/bundle.sigstore.json");
const INDEX_DIGEST: &str =
    "sha256:c65807f0db417acb213e4e982c1be730f93a58f34a06ff5115c81b0fc0fa8ddf";
const BUNDLE_DIGEST: &str =
    "sha256:ef73c4c414c864c80052c4a8b25cfe39c347b50f202490757c931c7b96e29483";

/// The signed image index, its signature bundle and the referrers index that names the bundle.
pub struct Podinfo {
    pub image: Image,
    pub bundle: Image,
    pub referrers: Image,
}

impl Podinfo {
    /// The fixture; an error when a file no longer has the bytes that were signed.
    pub fn load() -> TestResult<Self> {
        let image = Image::raw(INDEX, INDEX_TYPE, &[]);
        // The bundle manifest's config is the OCI empty descriptor: `{}`.
        let bundle = Image::raw(BUNDLE_MANIFEST, MANIFEST_TYPE, &[b"{}", BUNDLE]);
        for (found, expected) in [(&image, INDEX_DIGEST), (&bundle, BUNDLE_DIGEST)] {
            if found.digest != expected {
                let found = &found.digest;
                return Err(format!("the podinfo fixture changed: {found}, not {expected}").into());
            }
        }
        let referrers = Image::referrers(BUNDLE_TYPE, &[&bundle]);
        Ok(Self {
            image,
            bundle,
            referrers,
        })
    }

    /// Serves the image as `stefanprodan/podinfo:7.0.0` with its signature, as GHCR does: the
    /// bundle by digest and the referrers index under the `sha256-<hex>` tag.
    pub fn serve(&self, registry: &RegistryStub) {
        registry.untagged(REPOSITORY, &self.bundle);
        registry.image(REPOSITORY, TAG, &self.image);
        let referrers_tag = self.image.digest.replacen(':', "-", 1);
        registry.image(REPOSITORY, &referrers_tag, &self.referrers);
    }
}
