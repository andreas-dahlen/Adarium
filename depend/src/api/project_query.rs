//! The `?project=<id>` parameter that every per-project endpoint takes, and
//! finding the project it names.

use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use serde::Deserialize;

use super::api_returns::{ApiFailure, bad_request, internal_error, not_found};
use super::api_router::ApiState;
use super::project_id::find_project;
use crate::project::{DiscoveredProject, discover_projects};

/// The query string of a per-project endpoint: `?project=<id>`.
#[derive(Deserialize)]
pub(super) struct ApiProjectQuery {
    pub project: Option<String>,
}

/// The project id a request names. A missing, empty or malformed query is a
/// JSON `400`. Handlers take the query as `Result<Query<…>, QueryRejection>`
/// so that a malformed one reaches this function instead of producing
/// axum's plain-text `400`.
pub(super) fn project_id_from(
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<String, ApiFailure> {
    match query {
        Ok(Query(ApiProjectQuery { project: Some(id) })) if !id.is_empty() => Ok(id),
        _ => Err(bad_request(
            "the `project` query parameter is missing or empty",
        )),
    }
}

/// The discovered project whose id is exactly `project_id`: `500` if
/// discovery fails, `404` if no project has that id. The id is only compared,
/// never joined onto a path.
///
/// Discovery walks the filesystem: call this inside `spawn_blocking`.
pub(super) fn find_requested_project(
    state: &ApiState,
    project_id: &str,
) -> Result<DiscoveredProject, ApiFailure> {
    let exclusions: Vec<&str> = state.exclusions.iter().map(String::as_str).collect();

    let projects = discover_projects(&state.root, &exclusions)
        .map_err(|error| internal_error(error.to_string()))?;

    find_project(&state.root, &projects, project_id)
        .cloned()
        .ok_or_else(|| not_found("unknown project"))
}
