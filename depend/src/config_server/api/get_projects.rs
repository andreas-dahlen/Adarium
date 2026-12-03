use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;

use crate::config_server::api_router::{ApiError, ApiState};
use crate::project::{DiscoveredProject, discover_projects};

#[derive(Debug, Serialize)]
pub(in crate::config_server) struct ProjectList {
    projects: Vec<ProjectSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectSummary {
    /// The project root relative to `--root`, `/`-separated; `.` for the
    /// root itself. An identifier: other endpoints match it against the
    /// discovered projects and never join it onto a path.
    id: String,
    /// For display: the project directory's name (for `.`, the name of the
    /// `--root` directory). Not unique and not an identifier.
    name: String,
    /// The `id` of the closest project that contains this one; `null` for a
    /// top-level project.
    parent_id: Option<String>,
}

/// `GET /api/projects`: every project (directory with a `depend.json`) under
/// `--root`, in discovery order. The paths are sorted, so a parent always
/// comes before its children.
pub(in crate::config_server) async fn get_projects(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<ProjectList>, (StatusCode, Json<ApiError>)> {
    let root = state.root.clone();

    // Discovery walks the filesystem, so it stays off the async runtime.
    let projects = tokio::task::spawn_blocking(move || {
        let exclusions: Vec<&str> = state.exclusions.iter().map(String::as_str).collect();
        discover_projects(&state.root, &exclusions)
    })
    .await
    .map_err(|error| internal_error(error.to_string()))?
    .map_err(|error| internal_error(error.to_string()))?;

    let projects = projects
        .iter()
        .map(|project| {
            project_summary(&root, project).ok_or_else(|| {
                // Unreachable while discovery only returns paths under the
                // root. The path goes to the log only, never to the client.
                log::error!(
                    "discovered project {} is not under --root {}",
                    project.root.display(),
                    root.display()
                );
                internal_error("a discovered project is outside --root".to_string())
            })
        })
        .collect::<Result<_, _>>()?;

    Ok(Json(ProjectList { projects }))
}

/// `None` if the project or its parent is not under `root`.
fn project_summary(root: &Path, project: &DiscoveredProject) -> Option<ProjectSummary> {
    let id = relative_id(root, &project.root)?;

    let parent_id = match project.parent.as_deref() {
        Some(parent) => Some(relative_id(root, parent)?),
        None => None,
    };

    let name = project
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| id.clone());

    Some(ProjectSummary {
        id,
        name,
        parent_id,
    })
}

/// The id of the project at the absolute `project_root`: relative to `root`,
/// `/`-separated, `.` for `root` itself. `None` if `project_root` is not under
/// `root`: an id is never an absolute path.
fn relative_id(root: &Path, project_root: &Path) -> Option<String> {
    let relative = project_root.strip_prefix(root).ok()?;

    let segments: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();

    if segments.is_empty() {
        Some(".".to_string())
    } else {
        Some(segments.join("/"))
    }
}

fn internal_error(message: String) -> (StatusCode, Json<ApiError>) {
    log::error!("GET /api/projects failed: {message}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::config::CONFIG_FILE_NAME;
    use crate::config_server::api_router::api_router;
    use crate::config_server::test_http::{TestResponse, request};

    use super::*;

    fn write_config(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), "{}").unwrap();
    }

    async fn get(root: &Path, exclusions: &[&str]) -> TestResponse {
        let state = Arc::new(ApiState {
            root: root.to_path_buf(),
            exclusions: exclusions.iter().map(|value| value.to_string()).collect(),
        });

        request(api_router(state), "GET", "/projects").await
    }

    /// The `name` of the project at `root` itself: a tempdir's random name.
    fn root_name(root: &Path) -> String {
        root.file_name().unwrap().to_string_lossy().into_owned()
    }

    fn assert_json(response: &TestResponse, body: &str) {
        assert_eq!(response.status, 200);
        assert_eq!(response.header("content-type"), Some("application/json"));
        assert_eq!(response.body, body);
    }

    #[tokio::test]
    async fn lists_the_root_project_as_dot() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path());

        assert_json(
            &get(temp.path(), &[]).await,
            &format!(
                r#"{{"projects":[{{"id":".","name":"{}","parentId":null}}]}}"#,
                root_name(temp.path())
            ),
        );
    }

    #[tokio::test]
    async fn lists_nested_projects_by_relative_id() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path());
        write_config(&temp.path().join("packages/core"));
        write_config(&temp.path().join("apps/web"));

        assert_json(
            &get(temp.path(), &[]).await,
            &format!(
                concat!(
                    r#"{{"projects":["#,
                    r#"{{"id":".","name":"{}","parentId":null}},"#,
                    r#"{{"id":"apps/web","name":"web","parentId":"."}},"#,
                    r#"{{"id":"packages/core","name":"core","parentId":"."}}"#,
                    r#"]}}"#,
                ),
                root_name(temp.path())
            ),
        );
    }

    #[tokio::test]
    async fn lists_the_hierarchy_with_parent_ids() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path());
        write_config(&temp.path().join("packages/a"));
        write_config(&temp.path().join("packages/a/inner"));

        assert_json(
            &get(temp.path(), &[]).await,
            &format!(
                concat!(
                    r#"{{"projects":["#,
                    r#"{{"id":".","name":"{}","parentId":null}},"#,
                    r#"{{"id":"packages/a","name":"a","parentId":"."}},"#,
                    r#"{{"id":"packages/a/inner","name":"inner","parentId":"packages/a"}}"#,
                    r#"]}}"#,
                ),
                root_name(temp.path())
            ),
        );
    }

    #[tokio::test]
    async fn without_a_root_config_top_level_projects_have_null_parent_ids() {
        let temp = tempfile::tempdir().unwrap();
        write_config(&temp.path().join("apps/web"));
        write_config(&temp.path().join("packages/core"));

        assert_json(
            &get(temp.path(), &[]).await,
            concat!(
                r#"{"projects":["#,
                r#"{"id":"apps/web","name":"web","parentId":null},"#,
                r#"{"id":"packages/core","name":"core","parentId":null}"#,
                r#"]}"#,
            ),
        );
    }

    #[tokio::test]
    async fn without_any_config_the_list_is_empty() {
        let temp = tempfile::tempdir().unwrap();

        assert_json(&get(temp.path(), &[]).await, r#"{"projects":[]}"#);
    }

    #[tokio::test]
    async fn excluded_directories_are_not_listed() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path());
        write_config(&temp.path().join("vendor/lib"));

        assert_json(
            &get(temp.path(), &["vendor"]).await,
            &format!(
                r#"{{"projects":[{{"id":".","name":"{}","parentId":null}}]}}"#,
                root_name(temp.path())
            ),
        );
    }

    #[tokio::test]
    async fn other_methods_are_not_allowed() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(ApiState {
            root: temp.path().to_path_buf(),
            exclusions: Vec::new(),
        });

        let response = request(api_router(state), "POST", "/projects").await;

        assert_eq!(response.status, 405);
    }

    #[test]
    fn relative_id_is_relative_and_slash_separated() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/work")).as_deref(), Some("."));
        assert_eq!(
            relative_id(&root, Path::new("/work/a/b")).as_deref(),
            Some("a/b")
        );
    }

    #[test]
    fn relative_id_is_none_outside_the_root() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/elsewhere/a")), None);
        assert_eq!(relative_id(&root, Path::new("/workshop")), None);
    }

    #[test]
    fn summary_is_none_when_the_project_or_its_parent_is_outside_the_root() {
        let root = PathBuf::from("/work");
        let outside = DiscoveredProject {
            root: PathBuf::from("/elsewhere"),
            nested_roots: Vec::new(),
            parent: None,
        };
        let outside_parent = DiscoveredProject {
            root: PathBuf::from("/work/a"),
            nested_roots: Vec::new(),
            parent: Some(PathBuf::from("/elsewhere")),
        };

        assert!(project_summary(&root, &outside).is_none());
        assert!(project_summary(&root, &outside_parent).is_none());
    }

    #[test]
    fn summary_names_the_directory_and_identifies_the_parent() {
        let root = PathBuf::from("/work");
        let project = DiscoveredProject {
            root: PathBuf::from("/work/packages/a/inner"),
            nested_roots: Vec::new(),
            parent: Some(PathBuf::from("/work/packages/a")),
        };

        let summary = project_summary(&root, &project).unwrap();

        assert_eq!(summary.id, "packages/a/inner");
        assert_eq!(summary.name, "inner");
        assert_eq!(summary.parent_id.as_deref(), Some("packages/a"));
    }

    #[test]
    fn a_root_without_a_directory_name_is_named_by_its_id() {
        let root = PathBuf::from("/");
        let project = DiscoveredProject {
            root: PathBuf::from("/"),
            nested_roots: Vec::new(),
            parent: None,
        };

        let summary = project_summary(&root, &project).unwrap();

        assert_eq!(summary.name, ".");
        assert_eq!(summary.parent_id, None);
    }
}
