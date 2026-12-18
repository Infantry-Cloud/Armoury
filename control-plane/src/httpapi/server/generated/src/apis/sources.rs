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
pub enum ListFeedsResponse {
    /// Each feed in the strip's order; read-only, no URL, secret or package name.
    Status200_EachFeedInTheStrip
    (models::FeedList)
    ,
    /// No valid session (code `unauthenticated`).
    Status401_NoValidSession
    (models::Error)
}




/// Sources
#[async_trait]
#[allow(clippy::ptr_arg)]
pub trait Sources<E: std::fmt::Debug + Send + Sync + 'static = ()>: super::ErrorHandler<E> {
    type Claims;

    /// List each feed's newest versions, last success and last failure (Settings → Sources).
    ///
    /// ListFeeds - GET /api/v1/feeds
    async fn list_feeds(
    &self,
    
    method: &Method,
    host: &Host,
    cookies: &CookieJar,
        claims: &Self::Claims,
    ) -> Result<ListFeedsResponse, E>;
}
