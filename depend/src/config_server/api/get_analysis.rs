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
    project: ProjectData,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectData {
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

/// `GET /api/project/#project_id`: every project (directory with a `depend.json`) under
/// `--root`, in discovery order. The paths are sorted, so a parent always
/// comes before its children.
pub(in crate::config_server) async fn get_analysis(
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
    log::error!("GET /api/project failed: {message}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}
