use axum::Json;
use axum::http::StatusCode;
use serde::Serialize;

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
