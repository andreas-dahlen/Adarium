//! Routes under `/api`: the frontend's interface to the Rust backend.
//!
//! Handlers live in `api/`, one file per handler, and are registered in
//! `api_router`. Rules for every endpoint:
//! - handlers are thin adapters over `project::` and `config::`: parse the
//!   request, call the owning component, map the result to a DTO in the
//!   handler's file;
//! - filesystem and CPU-heavy work runs in `tokio::task::spawn_blocking`;
//! - clients never send filesystem paths; projects are addressed by the ids
//!   `GET /api/projects` returns, which are only matched against discovered
//!   projects, never joined onto `root`;
//! - no endpoint that writes until a per-launch token and a `Host` check
//!   exist (authentication is added here, when that first endpoint needs it).

use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde::Serialize;

use super::api;

/// The JSON body of every API error response.
#[derive(Serialize)]
pub(super) struct ApiError {
    error: String,
}

impl ApiError {
    pub(super) fn new(error: impl Into<String>) -> Self {
        Self {
            error: error.into(),
        }
    }
}

/// What every API handler can see, shared through an `Arc`.
///
/// `root` and `exclusions` are the `--root` and `--exclude` arguments. Handlers
/// pass them to `project::` to find projects; they never join client input onto
/// `root`.
#[derive(Clone)]
pub(super) struct ApiState {
    pub root: PathBuf,
    pub exclusions: Vec<String>,
}

/// The API's router, meant to be nested at `/api`.
///
/// It has its own fallback, so a request under `/api` that matches no
/// endpoint gets a JSON 404 instead of inheriting the frontend's fallback.
pub(super) fn api_router(state: Arc<ApiState>) -> Router {
    Router::new()
        .route("/projects", get(api::get_projects))
        .fallback(api_not_found)
        .with_state(state)
}

/// JSON 404 for any API path that matches no endpoint, for every method.
pub(super) async fn api_not_found() -> (StatusCode, Json<ApiError>) {
    (StatusCode::NOT_FOUND, Json(ApiError::new("not found")))
}

/// State for router tests that never touch the filesystem.
#[cfg(test)]
pub(super) fn test_state() -> Arc<ApiState> {
    Arc::new(ApiState {
        root: PathBuf::from("/nonexistent"),
        exclusions: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_server::test_http::{TestResponse, request};

    fn assert_json_404(response: &TestResponse, label: &str) {
        assert_eq!(response.status, 404, "{label}");
        assert_eq!(
            response.header("content-type"),
            Some("application/json"),
            "{label}"
        );
        assert_eq!(response.body, r#"{"error":"not found"}"#, "{label}");
    }

    #[tokio::test]
    async fn unknown_paths_are_json_404() {
        for path in ["/", "/anything", "/projects/core/config"] {
            assert_json_404(&request(api_router(test_state()), "GET", path).await, path);
        }
    }

    #[tokio::test]
    async fn every_method_gets_the_json_404() {
        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            let response = request(api_router(test_state()), method, "/anything").await;
            assert_json_404(&response, method);
        }
    }

    #[tokio::test]
    async fn head_gets_a_404_without_a_body() {
        let response = request(api_router(test_state()), "HEAD", "/anything").await;

        assert_eq!(response.status, 404);
        assert_eq!(response.body, "");
    }

    /// Nested at `/api` the router keeps its own fallback: the outer
    /// router's fallback (standing in for the frontend's) is not inherited.
    #[tokio::test]
    async fn nested_at_api_it_keeps_its_own_fallback() {
        let app = || {
            Router::new()
                .nest("/api", api_router(test_state()))
                .fallback(|| async { "outer fallback" })
        };

        for path in ["/api", "/api/unknown", "/api/projects/core/config"] {
            assert_json_404(&request(app(), "GET", path).await, path);
        }

        let delete = request(app(), "DELETE", "/api/unknown").await;
        assert_json_404(&delete, "DELETE /api/unknown");

        // Outside `/api` the outer fallback still applies.
        assert_eq!(
            request(app(), "GET", "/apiary").await.body,
            "outer fallback"
        );
    }
}
