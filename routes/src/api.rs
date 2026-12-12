use axum::{Router, extract::DefaultBodyLimit, middleware};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;

pub fn api(
    store: RecordStore,
    access: Access,
    gateway: Gateway,
    organization_provider: Option<String>,
    rum: bochi_ai_rum_config::Settings,
) -> Router {
    let guard = middleware::from_fn_with_state(access.clone(), bochi_ai_extractors::require_admin);
    let admin = crate::records::routes(store.clone())
        .merge(crate::subscriptions::routes_with_client(
            store.clone(),
            gateway.provider_client(),
        ))
        .merge(crate::system::telemetry(rum))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .merge(crate::captures::routes(store.clone()))
        .merge(crate::inference::admin_routes(gateway.clone()));
    let protected = Router::new()
        .merge(admin)
        .merge(crate::records::compat_routes(store))
        .merge(crate::inference::organization_routes(
            gateway.clone(),
            organization_provider,
        ))
        .route_layer(guard);
    crate::system::health()
        .merge(protected)
        .merge(crate::inference::routes(gateway))
        .merge(crate::access::routes(access))
}
