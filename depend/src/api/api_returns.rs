use axum::Json;
use axum::http::StatusCode;
use serde::Serialize;

use crate::project::DiscoveryRootUnreadable;

/// The JSON body of every API error response.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "ApiError"))]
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
    log::error!("API request failed: {message}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}

/// `500` for a failed project discovery. The full error, which names the
/// server's directory, goes to the log only: responses never contain an
/// absolute path. The body is the cause, the `io::Error`'s message, and a
/// generic message for any other error.
pub(super) fn discovery_failed(error: Box<dyn std::error::Error + Send + Sync>) -> ApiFailure {
    log::error!("API request failed: {error}");
    let message = match error.downcast_ref::<DiscoveryRootUnreadable>() {
        Some(unreadable) => unreadable.error.to_string(),
        None => "project discovery failed".to_string(),
    };
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

    use super::*;

    fn body(failure: &ApiFailure) -> &str {
        &failure.1.0.error
    }

    #[test]
    fn a_discovery_failure_sends_only_its_cause() {
        let error = DiscoveryRootUnreadable {
            root: PathBuf::from("/secret/workspace"),
            error: io::Error::new(io::ErrorKind::PermissionDenied, "Permission denied"),
        };

        let failure = discovery_failed(Box::new(error));

        assert_eq!(failure.0, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body(&failure), "Permission denied");
    }

    #[test]
    fn any_other_discovery_error_sends_a_generic_message() {
        let failure = discovery_failed("could not read /secret/workspace".into());

        assert_eq!(failure.0, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body(&failure), "project discovery failed");
    }
}
