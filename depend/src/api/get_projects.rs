use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde::Serialize;

use super::project_id::{path_to_id, project_name, relative_id};
use crate::api::api_problems::{ApiCause, cause};
use crate::api::api_returns::{ApiFailure, discovery_failed, internal_error};
use crate::api::api_router::ApiState;

use crate::project::{DiscoveredProject, DiscoveryProblem, discover_projects, owning_project};

/// A discovery that couldn't list the server's directory is a `500`, never
/// a `failed` list: no project can be served without it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "ProjectList"))]
#[serde(tag = "status", rename_all = "kebab-case")]
pub(super) enum ApiProjectList {
    /// Discovery read everything below the server's directory.
    Ok(ApiProjectDiscovery),
    /// Discovery couldn't read some paths, so a project inside one of them
    /// may be missing from `projects`.
    Partial(ApiProjectDiscovery),
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ProjectDiscovery"))]
pub(super) struct ApiProjectDiscovery {
    projects: Vec<ApiProjectSummary>,
    /// What discovery couldn't read, sorted by path. `[]` exactly when the
    /// list is `ok`.
    problems: Vec<ApiDiscoveryProblem>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ProjectSummary"))]
#[serde(rename_all = "camelCase")]
struct ApiProjectSummary {
    /// The project root relative to the server's directory, `/`-separated; `.` for the
    /// root itself. An identifier: other endpoints match it against the
    /// discovered projects and never join it onto a path.
    id: String,
    /// For display: the project directory's name (for `.`, the name of the
    /// server's directory). Not unique and not an identifier.
    name: String,
    /// The `id` of the closest project that contains this one; `null` for a
    /// top-level project.
    parent_id: Option<String>,
}

/// `project::DiscoveryProblem`: a path discovery couldn't read. A project
/// inside it may be missing. `recurse` doesn't say whether a directory
/// couldn't be listed or an entry couldn't be inspected, so there is no
/// `kind`.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "DiscoveryProblem"))]
#[serde(rename_all = "camelCase")]
struct ApiDiscoveryProblem {
    /// Relative to the server's directory, in the id encoding; `.` is the
    /// server's directory itself, when its listing stopped partway.
    path: String,
    /// The project that owns the path, whose nested projects may then be
    /// incomplete; `null` when no listed project contains it, so it concerns
    /// only the run.
    project_id: Option<String>,
    cause: ApiCause,
}

/// `GET /api/projects`: every project (directory with a `depend.json`) under
/// the server's directory, in discovery order, and what discovery couldn't
/// read. The paths are sorted, so a parent always comes before its children.
pub(super) async fn get_projects(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<ApiProjectList>, ApiFailure> {
    let root = state.root.clone();

    // Discovery walks the filesystem, so it stays off the async runtime.
    let discovery =
        tokio::task::spawn_blocking(move || discover_projects(&state.root, &state.exclusions))
            .await
            .map_err(|error| internal_error(error.to_string()))?
            .map_err(discovery_failed)?;

    let projects = discovery
        .projects
        .iter()
        .map(|project| project_summary(&root, project).ok_or_else(|| outside_root(&root, project)))
        .collect::<Result<_, _>>()?;

    let problems = discovery
        .problems
        .iter()
        .map(|problem| discovery_problem(&root, &discovery.projects, problem))
        .collect::<Result<_, _>>()?;

    let listing = ApiProjectDiscovery { projects, problems };
    Ok(Json(if discovery.is_complete() {
        ApiProjectList::Ok(listing)
    } else {
        ApiProjectList::Partial(listing)
    }))
}

/// Unreachable while discovery only returns paths under the root. The path
/// goes to the log only, never to the client.
fn outside_root(root: &Path, project: &DiscoveredProject) -> ApiFailure {
    log::error!(
        "discovered project {} is not under the server's directory {}",
        project.root.display(),
        root.display()
    );
    internal_error("a discovered project is outside the server's directory".to_string())
}

fn discovery_problem(
    root: &Path,
    projects: &[DiscoveredProject],
    problem: &DiscoveryProblem,
) -> Result<ApiDiscoveryProblem, ApiFailure> {
    let project_id = match owning_project(projects, &root.join(&problem.path)) {
        Some(project) => {
            Some(relative_id(root, &project.root).ok_or_else(|| outside_root(root, project))?)
        }
        None => None,
    };

    Ok(ApiDiscoveryProblem {
        path: path_to_id(&problem.path),
        project_id,
        cause: cause(&problem.error),
    })
}

/// `None` if the project or its parent is not under `root`.
fn project_summary(root: &Path, project: &DiscoveredProject) -> Option<ApiProjectSummary> {
    let id = relative_id(root, &project.root)?;

    let parent_id = match project.parent.as_deref() {
        Some(parent) => Some(relative_id(root, parent)?),
        None => None,
    };

    let name = project_name(project, &id);

    Some(ApiProjectSummary {
        id,
        name,
        parent_id,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::api::api_router::api_router;
    use crate::config::CONFIG_FILE_NAME;
    use crate::test_http::{TestResponse, request};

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
                r#"{{"status":"ok","projects":[{{"id":".","name":"{}","parentId":null}}],"problems":[]}}"#,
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
                    r#"{{"status":"ok","projects":["#,
                    r#"{{"id":".","name":"{}","parentId":null}},"#,
                    r#"{{"id":"apps/web","name":"web","parentId":"."}},"#,
                    r#"{{"id":"packages/core","name":"core","parentId":"."}}"#,
                    r#"],"problems":[]}}"#,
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
                    r#"{{"status":"ok","projects":["#,
                    r#"{{"id":".","name":"{}","parentId":null}},"#,
                    r#"{{"id":"packages/a","name":"a","parentId":"."}},"#,
                    r#"{{"id":"packages/a/inner","name":"inner","parentId":"packages/a"}}"#,
                    r#"],"problems":[]}}"#,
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
                r#"{"status":"ok","projects":["#,
                r#"{"id":"apps/web","name":"web","parentId":null},"#,
                r#"{"id":"packages/core","name":"core","parentId":null}"#,
                r#"],"problems":[]}"#,
            ),
        );
    }

    #[tokio::test]
    async fn without_any_config_the_list_is_empty() {
        let temp = tempfile::tempdir().unwrap();

        assert_json(
            &get(temp.path(), &[]).await,
            r#"{"status":"ok","projects":[],"problems":[]}"#,
        );
    }

    #[tokio::test]
    async fn excluded_directories_are_not_listed() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path());
        write_config(&temp.path().join("vendor/lib"));

        assert_json(
            &get(temp.path(), &["vendor"]).await,
            &format!(
                r#"{{"status":"ok","projects":[{{"id":".","name":"{}","parentId":null}}],"problems":[]}}"#,
                root_name(temp.path())
            ),
        );
    }

    /// A directory discovery can't read makes the list partial. Its problem
    /// names the project that owns the path, or no project when none does.
    #[cfg(unix)]
    #[tokio::test]
    async fn an_incomplete_discovery_is_partial_and_names_what_it_couldnt_read() {
        use std::os::unix::fs::PermissionsExt;
        let set_mode = |path: &Path, mode: u32| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(&root.join("packages/a"));
        write_config(&root.join("packages/a/locked/inner"));
        fs::create_dir_all(root.join("tools/locked")).unwrap();
        set_mode(&root.join("packages/a/locked"), 0o000);
        set_mode(&root.join("tools/locked"), 0o000);
        let readable = fs::read_dir(root.join("tools/locked")).is_ok();

        let response = get(root, &[]).await;
        set_mode(&root.join("packages/a/locked"), 0o755);
        set_mode(&root.join("tools/locked"), 0o755);
        if readable {
            eprintln!("skipped: permissions don't prevent listing here (running as root?)");
            return;
        }

        assert_json(
            &response,
            concat!(
                r#"{"status":"partial","projects":["#,
                r#"{"id":"packages/a","name":"a","parentId":null}"#,
                r#"],"problems":["#,
                r#"{"path":"packages/a/locked","projectId":"packages/a","cause":"permission-denied"},"#,
                r#"{"path":"tools/locked","projectId":null,"cause":"permission-denied"}"#,
                r#"]}"#,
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
