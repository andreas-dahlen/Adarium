use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::routing::any;

use super::api_router::{ApiState, api_not_found, api_router};
use super::frontend_routes::frontend_routes;

/// The config server's complete router: the API under `/api`, the frontend
/// everywhere else.
///
/// `api_router` has its own fallback, so unknown API paths get its JSON 404
/// and never the frontend's fallback (SPA `index.html`, or 503 without a
/// frontend). axum's `nest("/api")` matches `/api` and `/api/...` but not
/// `/api/` itself, so that path is routed to `api_not_found` explicitly.
pub(super) fn create_router(frontend_dir: Option<&Path>, state: Arc<ApiState>) -> Router {
    frontend_routes(frontend_dir)
        .nest("/api", api_router(state))
        .route("/api/", any(api_not_found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_server::api_router::test_state;
    use crate::config_server::test_http::{TestResponse, request};
    use std::fs;

    const INDEX_HTML: &str = "<!doctype html><title>depend</title>";

    fn frontend_fixture() -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("index.html"), INDEX_HTML).unwrap();
        fs::create_dir(temp.path().join("assets")).unwrap();
        fs::write(temp.path().join("assets/app.js"), "console.log(1)").unwrap();
        temp
    }

    fn assert_api_404(response: &TestResponse, label: &str) {
        assert_eq!(response.status, 404, "{label}");
        assert_eq!(
            response.header("content-type"),
            Some("application/json"),
            "{label}"
        );
        assert_eq!(response.body, r#"{"error":"not found"}"#, "{label}");
    }

    const API_PATHS: [&str; 5] = [
        "/api",
        "/api/",
        "/api/unknown",
        "/api/x/y",
        "/api/assets/app.js",
    ];

    #[tokio::test]
    async fn api_paths_are_json_404_with_a_frontend() {
        let frontend = frontend_fixture();

        for path in API_PATHS {
            let response = request(
                create_router(Some(frontend.path()), test_state()),
                "GET",
                path,
            )
            .await;
            assert_api_404(&response, path);
        }
    }

    #[tokio::test]
    async fn api_paths_are_json_404_without_a_frontend() {
        for path in API_PATHS {
            assert_api_404(
                &request(create_router(None, test_state()), "GET", path).await,
                path,
            );
        }
    }

    #[tokio::test]
    async fn api_paths_are_json_404_for_every_method() {
        let frontend = frontend_fixture();

        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            for path in ["/api", "/api/", "/api/x"] {
                let label = format!("{method} {path}");

                let with_frontend = create_router(Some(frontend.path()), test_state());
                assert_api_404(&request(with_frontend, method, path).await, &label);
                assert_api_404(
                    &request(create_router(None, test_state()), method, path).await,
                    &label,
                );
            }
        }
    }

    #[tokio::test]
    async fn paths_that_only_start_with_api_belong_to_the_frontend() {
        let frontend = frontend_fixture();

        for path in ["/apiary", "/api-docs", "/apis/x"] {
            let served = request(
                create_router(Some(frontend.path()), test_state()),
                "GET",
                path,
            )
            .await;
            assert_eq!(served.status, 200, "{path}");
            assert_eq!(served.body, INDEX_HTML, "{path}");

            let unavailable = request(create_router(None, test_state()), "GET", path).await;
            assert_eq!(unavailable.status, 503, "{path}");
        }
    }

    #[tokio::test]
    async fn frontend_behaviour_is_unchanged_with_a_frontend() {
        let frontend = frontend_fixture();
        let get = |path| {
            request(
                create_router(Some(frontend.path()), test_state()),
                "GET",
                path,
            )
        };

        let root = get("/").await;
        assert_eq!((root.status, root.body.as_str()), (200, INDEX_HTML));

        let route = get("/settings").await;
        assert_eq!((route.status, route.body.as_str()), (200, INDEX_HTML));

        let asset = get("/assets/app.js").await;
        assert_eq!((asset.status, asset.body.as_str()), (200, "console.log(1)"));

        for path in ["/assets/missing.js", "/favicon.ico"] {
            let missing = get(path).await;
            assert_eq!((missing.status, missing.body.as_str()), (404, ""), "{path}");
        }

        let post = request(
            create_router(Some(frontend.path()), test_state()),
            "POST",
            "/",
        )
        .await;
        assert_eq!(post.status, 405);
        assert_eq!(post.header("allow"), Some("GET,HEAD"));
    }

    #[tokio::test]
    async fn frontend_behaviour_is_unchanged_without_a_frontend() {
        for path in ["/", "/settings", "/assets/app.js"] {
            assert_eq!(
                request(create_router(None, test_state()), "GET", path)
                    .await
                    .status,
                503,
                "{path}"
            );
        }

        let post = request(create_router(None, test_state()), "POST", "/").await;
        assert_eq!(post.status, 405);
        assert_eq!(post.header("allow"), Some("GET,HEAD"));
    }
}
