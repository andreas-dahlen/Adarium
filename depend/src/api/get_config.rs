use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Serialize;

use crate::api::ApiState;
use crate::api::api_problems::{
    ApiConfigFailure, ApiConfigWarning, config_failure, config_warnings,
};
use crate::api::api_returns::{ApiFailure, internal_error};
use crate::api::project_query::{ApiProjectQuery, find_requested_project, project_id_from};
use crate::config::DependConfig;
use crate::project::load_project_config;

// Response types: `docs/doc.config-server-api.md`, *The generated TypeScript types* (`ConfigResult`).

/// A configuration is used whole or not at all, so it is never `partial`.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "ConfigResult"))]
#[serde(tag = "status", rename_all = "kebab-case")]
pub(super) enum ApiConfigResult {
    Ok(ApiProjectConfig),
    Failed(ApiFailedConfig),
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ProjectConfig"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiProjectConfig {
    project_id: String,
    config: DependConfig,
    /// What deserves attention in the configuration, which is used exactly
    /// as written. `[]` when there is nothing.
    warnings: Vec<ApiConfigWarning>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FailedConfig"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiFailedConfig {
    project_id: String,
    failure: ApiConfigFailure,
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

/// Discovery failure → 500, unknown id → 404. A configuration that fails
/// its checks (`docs/doc.design.md`, *Configuration Validity*) is a state of
/// the project: `Ok(Failed)`, with its typed reason. Warnings are returned
/// with the configuration.
fn config_result(state: &ApiState, project_id: String) -> Result<ApiConfigResult, ApiFailure> {
    let project = find_requested_project(state, &project_id)?;

    match load_project_config(&project.root) {
        Ok(loaded) => Ok(ApiConfigResult::Ok(ApiProjectConfig {
            project_id,
            warnings: config_warnings(&loaded.warnings),
            config: loaded.config,
        })),
        Err(failure) => {
            log::warn!("loading the config of project {project_id} failed: {failure}");
            Ok(ApiConfigResult::Failed(ApiFailedConfig {
                project_id,
                failure: config_failure(&failure),
            }))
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
                },
                "warnings": [{
                    "kind": "undeclared-namespace",
                    "rule": 0,
                    "field": "allowImports",
                    "namespace": "db",
                }],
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

    /// The failure of a configuration that can't be read or parsed is
    /// typed, with nothing but its kind and the data that kind needs.
    #[tokio::test]
    async fn a_configuration_that_cant_be_loaded_is_a_typed_failure() {
        for (contents, failure) in [
            (
                &b"not json"[..],
                json!({
                    "kind": "invalid",
                    "category": "syntax",
                    "line": 1,
                    "column": 2,
                    "message": "expected ident",
                }),
            ),
            (
                b"{\n  \"rule\": []\n}",
                json!({
                    "kind": "invalid",
                    "category": "data",
                    "line": 2,
                    "column": 8,
                    "message": "unknown field `rule`, expected one of `specifierPolicy`, `folders`, `files`, `rules`",
                }),
            ),
            (
                b"{",
                json!({ "kind": "invalid", "category": "eof", "line": 1, "column": 1, "message": "EOF while parsing an object" }),
            ),
            (b"\xef\xbb\xbf{}", json!({ "kind": "byte-order-mark" })),
            (b"{ \"rules\": \"\xff\" }", json!({ "kind": "not-utf8" })),
        ] {
            let temp = tempfile::tempdir().unwrap();
            fs::write(temp.path().join(CONFIG_FILE_NAME), contents).unwrap();

            let body = json_body(&get(temp.path(), "?project=.").await, 200);

            assert_eq!(
                body,
                json!({ "status": "failed", "projectId": ".", "failure": failure }),
                "{}",
                String::from_utf8_lossy(contents)
            );
        }
    }

    /// Every invalid pattern is listed with its declaration and globset's
    /// explanation. The checks are those every entry point applies
    /// (`docs/doc.design.md`, *Configuration Validity*).
    #[tokio::test]
    async fn invalid_patterns_are_listed_with_their_declarations() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{
                "folders": [{ "namespace": "app", "patterns": ["src/**", "src/["] }],
                "files": [{ "namespace": "x", "patterns": ["x/{"] }]
            }"#,
        );

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["status"], "failed");
        assert_eq!(body["failure"]["kind"], "invalid-patterns");
        let patterns = body["failure"]["patterns"].as_array().unwrap();
        let identity: Vec<_> = patterns
            .iter()
            .map(|pattern| {
                (
                    pattern["collection"].as_str().unwrap(),
                    pattern["declaration"].as_u64().unwrap(),
                    pattern["namespace"].as_str().unwrap(),
                    pattern["pattern"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            identity,
            [("folders", 0, "app", "src/["), ("files", 0, "x", "x/{")]
        );
        for pattern in patterns {
            let message = pattern["message"].as_str().unwrap();
            assert!(
                !message.is_empty() && !message.contains("src/["),
                "{message}"
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_unreadable_configuration_names_its_cause() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        let config = temp.path().join(CONFIG_FILE_NAME);
        fs::set_permissions(&config, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read(&config).is_ok();

        let body = json_body(&get(temp.path(), "?project=.").await, 200);
        fs::set_permissions(&config, fs::Permissions::from_mode(0o644)).unwrap();
        if readable {
            eprintln!("skipped: permissions don't prevent reading here (running as root?)");
            return;
        }

        assert_eq!(
            body["failure"],
            json!({ "kind": "unreadable", "cause": "permission-denied" })
        );
    }

    /// The configuration is returned as written, with every warning, typed.
    #[tokio::test]
    async fn a_configuration_with_warnings_is_returned_as_written() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{
                "folders": [
                    { "namespace": "", "patterns": ["/src/**"] },
                    { "namespace": "a", "patterns": ["lib/**"] },
                    { "namespace": "b", "patterns": ["lib/**"] }
                ],
                "rules": [{ "namespaces": [""], "allowImports": ["c"] }]
            }"#,
        );

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["status"], "ok");
        assert_eq!(body["config"]["folders"][0]["patterns"][0], "/src/**");
        assert_eq!(
            body["warnings"],
            json!([
                { "kind": "empty-declaration-namespace", "collection": "folders", "declaration": 0 },
                {
                    "kind": "never-matches",
                    "collection": "folders",
                    "declaration": 0,
                    "namespace": "",
                    "pattern": "/src/**",
                    "form": "leading-slash",
                },
                {
                    "kind": "dead-copy",
                    "collection": "folders",
                    "declaration": 1,
                    "namespace": "a",
                    "pattern": "lib/**",
                    "laterDeclaration": 2,
                    "laterNamespace": "b",
                },
                { "kind": "empty-rule-namespace", "rule": 0, "field": "namespaces" },
                { "kind": "undeclared-namespace", "rule": 0, "field": "allowImports", "namespace": "c" },
            ])
        );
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
