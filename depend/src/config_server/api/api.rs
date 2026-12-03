//! API endpoint handlers, one file per handler. `api_router` registers them;
//! shared types (`ApiState`, `ApiError`) live in `api_router.rs`.

mod get_analysis;
mod get_projects;

pub(super) use get_analysis::get_analysis;
pub(super) use get_projects::get_projects;
