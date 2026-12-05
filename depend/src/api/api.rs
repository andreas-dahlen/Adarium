//! The `/api` routes: the frontend's interface to the Rust backend.
//!
//! `api_router` registers the handlers (one file per handler) and documents
//! the rules every endpoint follows. `config_server` hosts this router; it
//! holds no API logic itself.

mod api_returns;
mod api_router;
#[path = "get_analysis/get_analysis.rs"]
mod get_analysis;
#[path = "get_config/get_config.rs"]
mod get_config;
mod get_projects;
mod project_id;
mod project_query;

pub(crate) use api_router::{ApiState, api_not_found, api_router};

#[cfg(test)]
pub(crate) use api_router::test_state;
