use axum::Json;
use axum::http::StatusCode;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiProjectFailure {
    pub project_id: String,
    pub error: String,
}

impl ApiProjectFailure {
    pub(super) fn new(project_id: String, error: impl ToString) -> Self {
        Self {
            project_id,
            error: error.to_string(),
        }
    }
}

/// The JSON body of every API error response.
#[derive(Serialize)]
pub(crate) struct ApiError {
    error: String,
}

impl ApiError {
    pub(super) fn new(error: impl Into<String>) -> Self {
        Self {
            error: error.into(),
        }
    }
}

/// An error response: its status and JSON body.
pub(super) type ApiFailure = (StatusCode, Json<ApiError>);

pub(super) fn bad_request(message: &str) -> ApiFailure {
    (StatusCode::BAD_REQUEST, Json(ApiError::new(message)))
}

pub(super) fn not_found(message: &str) -> ApiFailure {
    (StatusCode::NOT_FOUND, Json(ApiError::new(message)))
}

pub(super) fn internal_error(message: String) -> ApiFailure {
    log::error!("GET /api/analysis failed: {message}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}
