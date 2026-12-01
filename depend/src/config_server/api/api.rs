pub(super) fn api_router_handler() -> Router {
    Router::new()
        .route("/projects", get(api::projects::get_projects))
        .route("/config", get(api::config::get_config))
        .fallback(api_not_found)
}
