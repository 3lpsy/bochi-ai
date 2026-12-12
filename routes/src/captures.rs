use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, header},
    middleware,
    response::Response,
    routing::{get, post},
};
use bochi_ai_handlers_captures as handlers;
use bochi_ai_record_store::RecordStore;

pub(crate) fn routes(store: RecordStore) -> Router {
    Router::new()
        .route("/api/admin/request-captures", get(handlers::latest))
        .route("/api/admin/request-captures/search", post(handlers::search))
        .route("/api/admin/request-captures/stats", get(handlers::stats))
        .route("/api/admin/request-captures/{id}", get(handlers::detail))
        .route(
            "/api/admin/request-captures/{id}/body/{side}",
            get(handlers::body_page),
        )
        .route(
            "/api/admin/request-captures/{id}/restore",
            post(handlers::restore),
        )
        .layer(DefaultBodyLimit::max(8192))
        .layer(middleware::map_response(no_store))
        .with_state(store)
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
