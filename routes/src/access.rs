use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post, put},
};
use bochi_ai_access::Access;
use bochi_ai_handlers_identity as identity;
use bochi_ai_handlers_keys as keys;
use bochi_ai_handlers_reports as reports;

pub fn routes(access: Access) -> Router {
    let admin = Router::new()
        .route("/api/admin/keys", get(keys::list).post(keys::native::issue))
        .route(
            "/api/admin/keys/{key_id}",
            get(keys::native::read)
                .put(keys::native::update)
                .delete(keys::native::revoke),
        )
        .route(
            "/api/admin/keys/{key_id}/rotate",
            post(keys::native::rotate),
        )
        .route(
            "/api/admin/keys/{key_id}/credential",
            put(keys::update_credential),
        )
        .route("/key/generate", post(keys::generate))
        .route("/key/update", post(keys::update))
        .route("/key/rotate", post(keys::rotate))
        .route("/key/delete", post(keys::delete))
        .route("/key/block", post(keys::block))
        .route("/key/unblock", post(keys::unblock))
        .route(
            "/api/admin/oidc",
            get(identity::managed::get)
                .put(identity::managed::put)
                .delete(identity::managed::remove),
        )
        .route("/api/auth/mapping-preview", post(identity::mapping_preview))
        .route("/api/admin/budget-preview", get(reports::budget_preview))
        .route("/api/auth/config", get(identity::get).put(identity::update))
        .route_layer(middleware::from_fn_with_state(
            access.clone(),
            bochi_ai_extractors::require_admin,
        ));
    let auth = admin
        .route("/key/info", get(keys::info))
        .route("/api/spend", get(reports::spend_report))
        .route("/spend/logs/v2", get(reports::logs))
        .route("/api/session", get(identity::session))
        .route("/api/auth/status", get(identity::status))
        .route("/api/auth/login", get(identity::login))
        .route("/api/auth/callback", get(identity::callback))
        .route("/api/auth/logout", post(identity::logout))
        .route("/api/auth/bootstrap", post(identity::bootstrap))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(access.clone());
    auth.merge(crate::directory::routes(access.clone()).route_layer(
        middleware::from_fn_with_state(access, bochi_ai_extractors::require_admin),
    ))
}
