//! HTTP entrypoint: mounts the generated API routes and serves the web app from the same origin.

use std::{path::Path, sync::Arc};

use armoury_httpapi::apis::ErrorHandler;
use axum::{Router, routing::any};
use http::StatusCode;
use tower_http::services::{ServeDir, ServeFile};

use crate::health::Readiness;

/// Implements the API traits generated from `api/openapi.yaml`; each capability module holds
/// the handlers of its own operations.
#[derive(Clone, Debug)]
pub struct Api {
    pub readiness: Readiness,
    pub air_gapped: bool,
}

impl ErrorHandler for Api {}

/// The API under `/api`, and the web app (with `index.html` as the SPA fallback) everywhere else.
pub fn router(web_root: &Path, api: Api) -> Router {
    let web_app = ServeDir::new(web_root).fallback(ServeFile::new(web_root.join("index.html")));
    armoury_httpapi::server::new(Arc::new(api))
        // `{*rest}` needs a non-empty segment, so `/api` and `/api/` get their own 404 routes.
        .route("/api", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/", any(|| async { StatusCode::NOT_FOUND }))
        .route("/api/{*rest}", any(|| async { StatusCode::NOT_FOUND }))
        .fallback_service(web_app)
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use http::{Request, header::HOST};
    use tower::ServiceExt;

    use super::*;
    use crate::blob;

    /// An `Api` whose database and object store these tests never contact.
    fn api() -> Api {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy_with(sqlx::postgres::PgConnectOptions::new());
        let store = blob::Store::new(blob::Config {
            endpoint: "http://127.0.0.1:9".to_owned(),
            bucket: "armoury".to_owned(),
            region: "us-east-1".to_owned(),
            path_style: true,
            access_key_id: "unused".to_owned(),
            secret_access_key: "unused".to_owned(),
        })
        .unwrap();
        Api {
            readiness: Readiness::new(pool, store, "127.0.0.1:9".to_owned(), 1),
            air_gapped: false,
        }
    }

    /// Serves `uri` from a router whose web root holds only an `index.html`, then removes it.
    async fn get(test: &str, uri: &str) -> (StatusCode, String) {
        let root =
            std::env::temp_dir().join(format!("armoury-httpapi-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("index.html"), "<title>Armoury</title>").unwrap();

        let request = Request::get(uri)
            .header(HOST, "localhost")
            .body(Body::empty())
            .unwrap();
        let response = router(&root, api()).oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn healthz_reports_ok() {
        let (status, body) = get("healthz", "/api/v1/healthz").await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, r#"{"status":"ok"}"#)
        );
    }

    #[tokio::test]
    async fn client_routes_fall_back_to_the_web_app() {
        let (status, body) = get("spa", "/issues").await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "<title>Armoury</title>")
        );
    }

    #[tokio::test]
    async fn unknown_api_routes_are_not_found() {
        for (test, uri) in [
            ("unknown-api", "/api/v1/nothing-here"),
            ("api-root", "/api"),
            ("api-slash", "/api/"),
        ] {
            let (status, _) = get(test, uri).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        }
    }
}
