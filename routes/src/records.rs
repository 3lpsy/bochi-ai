use axum::{
    Router,
    routing::{get, post},
};
use bochi_ai_handlers_deployments as deployments;
use bochi_ai_handlers_records as records;
use bochi_ai_handlers_records::catalog;
use bochi_ai_handlers_reports as reports;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_policy::{GatewaySettingsConfigData, TeamPolicyConfigData};
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use bochi_ai_wire_providers::ProviderConfigData;
use bochi_ai_wire_subscriptions::SubscriptionAccountConfigData;
fn list<T: catalog::CatalogResource>() -> axum::routing::MethodRouter<RecordStore> {
    get(catalog::list::<T>).post(catalog::create::<T>)
}
fn item<T: catalog::CatalogResource>() -> axum::routing::MethodRouter<RecordStore> {
    get(catalog::get::<T>)
        .put(catalog::update::<T>)
        .delete(catalog::remove::<T>)
}
pub fn routes(store: RecordStore) -> Router {
    Router::new()
        .route(
            "/api/admin/records/models",
            list::<ModelDeploymentConfigData>(),
        )
        .route(
            "/api/admin/records/models/{id}",
            item::<ModelDeploymentConfigData>(),
        )
        .route("/api/admin/records/providers", list::<ProviderConfigData>())
        .route(
            "/api/admin/records/providers/{id}",
            item::<ProviderConfigData>(),
        )
        .route(
            "/api/admin/records/subscriptions",
            list::<SubscriptionAccountConfigData>(),
        )
        .route(
            "/api/admin/records/subscriptions/{id}",
            get(catalog::get::<SubscriptionAccountConfigData>)
                .put(catalog::update_account)
                .delete(catalog::remove::<SubscriptionAccountConfigData>),
        )
        .route(
            "/api/admin/records/pools",
            list::<SubscriptionPoolConfigData>(),
        )
        .route(
            "/api/admin/records/pools/{id}",
            item::<SubscriptionPoolConfigData>(),
        )
        .route(
            "/api/admin/records/policies",
            list::<TeamPolicyConfigData>(),
        )
        .route(
            "/api/admin/records/policies/{id}",
            item::<TeamPolicyConfigData>(),
        )
        .route(
            "/api/admin/records/settings",
            list::<GatewaySettingsConfigData>(),
        )
        .route(
            "/api/admin/records/settings/{id}",
            item::<GatewaySettingsConfigData>(),
        )
        .route(
            "/api/admin/records/{kind}",
            get(records::list).post(records::reject_create),
        )
        .route(
            "/api/admin/records/{kind}/{id}",
            get(records::get)
                .put(records::reject_update)
                .delete(records::reject_remove),
        )
        .route("/api/admin/audit", get(reports::audit))
        .route("/api/admin/requests", get(reports::request_logs))
        .route("/api/admin/usage", get(reports::usage))
        .route("/api/admin/overview", get(reports::overview))
        .route("/api/admin/model-presets", get(deployments::model_presets))
        .with_state(store)
}
pub fn compat_routes(store: RecordStore) -> Router {
    Router::new()
        .route("/model/new", post(deployments::create))
        .route("/model/update", post(deployments::update))
        .route("/model/delete", post(deployments::delete))
        .with_state(store)
}
