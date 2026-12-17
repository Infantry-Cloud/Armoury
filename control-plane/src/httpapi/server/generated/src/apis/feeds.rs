use async_trait::async_trait;
use axum::extract::*;
use axum_extra::extract::CookieJar;
use bytes::Bytes;
use headers::Host;
use http::Method;
use serde::{Deserialize, Serialize};

use crate::{models, types::*};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[must_use]
#[allow(clippy::large_enum_variant)]
pub enum ImportFeedBundleResponse {
    /// The bundle is active; each component is `activated` or `unchanged`.
    Status201_TheBundleIsActive
    (models::FeedBundleImport)
    ,
    /// The bundle is rejected as a whole (code `bundle_rejected`; the message gives the reason: unsigned, untrusted, corrupt, partial, or a CVE List delta on another base), or the upload stopped early (code `invalid_request`). The active feeds stay; a rejected bundle also marks them stale with the reason.
    Status400_TheBundleIsRejectedAsAWhole
    (models::Error)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
    ,
    /// The bundle is not newer than the active feeds (code `bundle_not_newer`, message \"This bundle is not newer than the active feeds\"; `details.older` and `details.unchanged` name the components), or another import is running (code `import_running`).
    Status409_TheBundleIsNotNewerThanTheActiveFeeds
    (models::Error)
    ,
    /// The bundle is larger than 8 GiB (code `payload_too_large`).
    Status413_TheBundleIsLargerThan
    (models::Error)
    ,
    /// The body is not `application/octet-stream` (code `unsupported_media_type`).
    Status415_TheBodyIsNot
    (models::Error)
}




/// Feeds
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Feeds<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// Import a signed offline feed bundle; all its components activate together or none.
    ///
    /// ImportFeedBundle - POST /api/v1/feed-bundles
    async fn import_feed_bundle(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
            body: &Bytes,
    ) -> Result<ImportFeedBundleResponse, E>;
}
