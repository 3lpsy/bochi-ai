use axum::{
    Router,
    routing::{any, get, post},
};
use bochi_ai_gateway::{Gateway, websocket::upgrade};
use bochi_ai_handlers_inference::{models, organization, requests};

pub fn routes(g: Gateway) -> Router {
    Router::new()
        .route("/v1/models", get(models::list))
        .route(
            "/v1/models/{alias}",
            get(models::detail).delete(requests::forward),
        )
        .route("/v1/responses", get(upgrade).post(requests::forward))
        .route("/v1/realtime", get(upgrade).post(requests::forward))
        .route("/v1/{*resource}", any(requests::forward))
        .route("/v1beta/{*resource}", any(requests::forward))
        .route("/upload/v1beta/{*resource}", any(requests::forward))
        .with_state(g)
}
pub fn admin_routes(g: Gateway) -> Router {
    Router::new()
        .route("/api/admin/playground/{model}", post(requests::playground))
        .with_state(g)
}
pub fn organization_routes(g: Gateway, provider: Option<String>) -> Router {
    Router::new()
        .route("/v1/organization/{*rest}", any(organization::forward))
        .with_state((g, provider))
}
