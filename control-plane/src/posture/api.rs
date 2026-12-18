//! The posture operations of the generated API (`GET /api/v1/posture` and Settings → Sources'
//! `GET /api/v1/feeds`, every role).

use armoury_httpapi::apis::{
    posture::{GetPostureResponse, Posture},
    sources::{ListFeedsResponse, Sources},
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;

use crate::{auth::Claims, httpapi::Api};

#[async_trait]
impl Posture for Api {
    type Claims = Claims;

    async fn get_posture(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetPostureResponse, ()> {
        match self.posture.answer().await {
            Ok(posture) => Ok(GetPostureResponse::Status200_TheFleetCounts(posture)),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading the posture failed");
                Err(())
            }
        }
    }
}

#[async_trait]
impl Sources for Api {
    type Claims = Claims;

    async fn list_feeds(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<ListFeedsResponse, ()> {
        match self.posture.feeds().await {
            Ok(feeds) => Ok(ListFeedsResponse::Status200_EachFeedInTheStrip(feeds)),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading the feeds failed");
                Err(())
            }
        }
    }
}
