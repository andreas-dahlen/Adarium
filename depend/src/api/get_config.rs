use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Serialize;

use crate::api::ApiState;
use crate::api::api_returns::{ApiFailure, ApiProjectFailure, internal_error};
use crate::api::project_query::{ApiProjectQuery, find_requested_project, project_id_from};
use crate::config::{DependConfig, load_depend_config};

// Response types: `docs/doc.config-server-api.md`, *The generated TypeScript types* (`ConfigResult`).

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "ConfigResult"))]
#[serde(tag = "status", rename_all = "kebab-case")]
pub(super) enum ApiConfigResult {
    Ok(ApiProjectConfig),
    Failed(ApiProjectFailure),
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ProjectConfig"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiProjectConfig {
    project_id: String,
    config: DependConfig,
}

pub(super) async fn get_config(
    State(state): State<Arc<ApiState>>,
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<Json<ApiConfigResult>, ApiFailure> {
    let project_id = project_id_from(query)?;

    // Discovery walks the filesystem and loading reads a file, so both stay
    // off the async runtime. A panic in the task is a 500.
    let result = tokio::task::spawn_blocking(move || config_result(&state, project_id))
        .await
        .map_err(|error| internal_error(error.to_string()))??;

    Ok(Json(result))
}

/// Discovery failure → 500, unknown id → 404. A `depend.json` that can't be
/// read or parsed is a state of the project: `Ok(Failed)`.
fn config_result(state: &ApiState, project_id: String) -> Result<ApiConfigResult, ApiFailure> {
    let project = find_requested_project(state, &project_id)?;

    match load_depend_config(&project.root) {
        Ok(config) => Ok(ApiConfigResult::Ok(ApiProjectConfig { project_id, config })),
        Err(error) => {
            log::warn!("loading the config of project {project_id} failed: {error}");
            Ok(ApiConfigResult::Failed(ApiProjectFailure::new(
                project_id, error,
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};

    use super::*;
    use crate::api::api_router::api_router;
    use crate::config::CONFIG_FILE_NAME;
    use crate::test_http::{TestResponse, request};

    fn write_config(root: &Path, dir: &str, contents: &str) {
        let dir = root.join(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), contents).unwrap();
    }

    async fn get(root: &Path, query: &str) -> TestResponse {
        let state = Arc::new(ApiState {
            root: root.to_path_buf(),
            exclusions: Vec::new(),
        });

        request(api_router(state), "GET", &format!("/config{query}")).await
    }

    fn json_body(response: &TestResponse, status: u16) -> Value {
        assert_eq!(response.status, status, "{}", response.body);
        assert_eq!(response.header("content-type"), Some("application/json"));
        serde_json::from_str(&response.body).unwrap()
    }

    #[tokio::test]
    async fn returns_the_config_without_a_default_policy() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{
                "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
                "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
            }"#,
        );

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(
            body,
            json!({
                "status": "ok",
                "projectId": ".",
                "config": {
                    "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
                    "files": [],
                    "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
                }
            })
        );
    }

    #[tokio::test]
    async fn returns_a_non_default_policy() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", r#"{ "specifierPolicy": "explicit" }"#);

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["config"]["specifierPolicy"], "explicit");
    }

    #[tokio::test]
    async fn returns_the_config_of_a_nested_project() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write_config(
            temp.path(),
            "packages/a",
            r#"{ "specifierPolicy": "source" }"#,
        );

        let body = json_body(&get(temp.path(), "?project=packages%2Fa").await, 200);

        assert_eq!(body["projectId"], "packages/a");
        assert_eq!(body["config"]["specifierPolicy"], "source");
    }

    #[tokio::test]
    async fn an_invalid_config_is_a_failed_project() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "not json");

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["status"], "failed");
        assert_eq!(body["projectId"], ".");
        assert!(body["error"].is_string());
    }

    #[tokio::test]
    async fn a_missing_or_empty_project_is_a_json_400() {
        let temp = tempfile::tempdir().unwrap();

        for query in ["", "?project=", "?other=1"] {
            let body = json_body(&get(temp.path(), query).await, 400);
            assert!(body["error"].is_string(), "{query}");
        }
    }

    #[tokio::test]
    async fn an_unknown_project_is_a_json_404() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");

        for query in ["?project=nope", "?project=..", "?project=%2Fetc"] {
            let body = json_body(&get(temp.path(), query).await, 404);
            assert_eq!(body, json!({ "error": "unknown project" }), "{query}");
        }
    }

    #[tokio::test]
    async fn other_methods_are_not_allowed() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(ApiState {
            root: temp.path().to_path_buf(),
            exclusions: Vec::new(),
        });

        let response = request(api_router(state), "POST", "/config?project=.").await;

        assert_eq!(response.status, 405);
    }
}
