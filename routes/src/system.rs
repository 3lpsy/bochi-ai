use axum::{Router, http::StatusCode, routing::get};
use bochi_ai_rum_config::{Settings, config_response};

pub fn health() -> Router {
    Router::new().route("/healthz", get(|| async { StatusCode::OK }))
}
pub fn telemetry(settings: Settings) -> Router {
    Router::new()
        .route("/api/admin/rum-config", get(config_response))
        .with_state(settings)
}
