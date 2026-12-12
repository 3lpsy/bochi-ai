use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};
use bochi_ai_handlers_subscriptions as handlers;
use bochi_ai_record_store::RecordStore;

/// Mount beneath the gateway's authenticated administrator and same-origin CSRF checks.
pub fn routes(store: RecordStore) -> Router {
    router(store, bochi_ai_subscriptions::Transport::default())
}

/// The compatible client supplies operator-selected trust roots. Disable redirects and use HTTPS.
pub fn routes_with_client(store: RecordStore, client: reqwest::Client) -> Router {
    router(
        store,
        bochi_ai_subscriptions::Transport {
            compatible: Some(client),
            subscription: None,
        },
    )
}
pub fn router(store: RecordStore, transport: bochi_ai_subscriptions::Transport) -> Router {
    Router::new()
        .route("/api/admin/subscriptions/status", get(handlers::status))
        .route(
            "/api/admin/subscriptions/connect",
            post(handlers::connect::start),
        )
        .route(
            "/api/admin/subscriptions/import",
            post(handlers::connect::import),
        )
        .route(
            "/api/admin/subscriptions/connect/{state}",
            get(handlers::connect::status),
        )
        .route(
            "/api/admin/subscriptions/connect/{state}/callback",
            post(handlers::connect::callback),
        )
        .route(
            "/api/admin/provider-catalog",
            get(handlers::provider_catalog),
        )
        .route(
            "/api/admin/providers/{id}/models",
            get(handlers::provider_models),
        )
        .route(
            "/api/admin/subscriptions/{id}/credential",
            get(handlers::managed::subscription)
                .put(handlers::managed::put_subscription)
                .delete(handlers::managed::remove_subscription),
        )
        .route(
            "/api/admin/subscriptions/{id}/quota",
            post(handlers::probe_quota),
        )
        .route(
            "/api/admin/subscriptions/{id}/refresh",
            post(handlers::refresh),
        )
        .route(
            "/api/admin/providers/{id}/credential",
            get(handlers::managed::provider)
                .post(handlers::set_token)
                .put(handlers::managed::put_provider)
                .delete(handlers::managed::remove_provider),
        )
        .route(
            "/api/admin/providers/{id}/test",
            post(handlers::test_provider),
        )
        .route("/api/admin/pools/{id}/preview", get(handlers::preview_pool))
        .layer(axum::Extension(transport))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(store)
}
