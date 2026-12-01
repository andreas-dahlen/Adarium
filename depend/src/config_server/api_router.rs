//! Routes under `/api`: the frontend's interface to the Rust backend.
//!
//! There are no endpoints yet. When they arrive:
//! - handlers are thin adapters over `project::` and `config::`: parse the
//!   request, call the owning component, map the result to a DTO here;
//! - clients never send filesystem paths; projects are addressed by ids
//!   derived from `project::discover_projects`;
//! - application state and authentication are added here, when an endpoint
//!   first needs them.

use axum::Json;
use axum::Router;
use axum::http::StatusCode;
use serde::Serialize;

/// The JSON body of every API error response.
#[derive(Serialize)]
pub(super) struct ApiError {
    error: String,
}

/// The API's router, meant to be nested at `/api`.
///
/// It has its own fallback, so a request under `/api` that matches no
/// endpoint gets a JSON 404 instead of inheriting the frontend's fallback.
pub(super) fn api_router() -> Router {
    Router::new().fallback(api_not_found)
}

/// JSON 404 for any API path that matches no endpoint, for every method.
pub(super) async fn api_not_found() -> (StatusCode, Json<ApiError>) {
    (
        StatusCode::NOT_FOUND,
        Json(ApiError {
            error: "not found".to_string(),
        }),
    )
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
            assert_json_404(&request(api_router(), "GET", path).await, path);
        }
    }

    #[tokio::test]
    async fn every_method_gets_the_json_404() {
        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            let response = request(api_router(), method, "/anything").await;
            assert_json_404(&response, method);
        }
    }

    #[tokio::test]
    async fn head_gets_a_404_without_a_body() {
        let response = request(api_router(), "HEAD", "/anything").await;

        assert_eq!(response.status, 404);
        assert_eq!(response.body, "");
    }

    /// Nested at `/api` the router keeps its own fallback: the outer
    /// router's fallback (standing in for the frontend's) is not inherited.
    #[tokio::test]
    async fn nested_at_api_it_keeps_its_own_fallback() {
        let app = || {
            Router::new()
                .nest("/api", api_router())
                .fallback(|| async { "outer fallback" })
        };

        for path in ["/api", "/api/projects", "/api/projects/core/config"] {
            assert_json_404(&request(app(), "GET", path).await, path);
        }

        let delete = request(app(), "DELETE", "/api/projects").await;
        assert_json_404(&delete, "DELETE /api/projects");

        // Outside `/api` the outer fallback still applies.
        assert_eq!(
            request(app(), "GET", "/apiary").await.body,
            "outer fallback"
        );
    }
}
