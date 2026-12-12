use std::collections::BTreeMap;

use crate::data as d;
use crate::schema::{Route, Scenario};

pub(crate) fn build(description: &str, routes: Vec<Route>) -> Scenario {
    Scenario {
        description: description.to_owned(),
        cookies: BTreeMap::new(),
        local_storage: BTreeMap::new(),
        clock_epoch_ms: d::CLOCK_EPOCH_MS,
        routes,
        sse: Vec::new(),
    }
}

pub(crate) fn populated() -> Result<Scenario, serde_json::Error> {
    let models = d::models();
    let providers = d::providers();
    let pools = d::pools();
    let policies = d::policies();
    let subscriptions = d::subscriptions();
    let mut routes = vec![
        Route::get_ok("/api/session", &d::session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::get_ok("/api/auth/config", &d::oidc_config())?,
        Route::post_ok("/api/auth/mapping-preview", &d::mapping_preview_no_match())?
            .with_body_contains("unknown-group"),
        Route::post_ok("/api/auth/mapping-preview", &d::mapping_preview())?,
        Route::get_ok("/api/admin/overview", &d::overview())?,
        Route::get_ok("/api/admin/usage", &d::usage_report())?,
        Route::get_ok("/api/spend", &d::spend_report())?,
        Route::get_ok("/api/admin/budget-preview", &d::budget_preview())?,
        Route::get_ok("/api/admin/requests", &d::request_logs())?,
        Route::get_ok(
            format!("/api/admin/records/requests/{}", d::SAMPLE_REQUEST_ID),
            &d::request_detail(),
        )?,
        Route::get_ok(
            format!(
                "/api/admin/records/requests/{}",
                d::SAMPLE_ARCHIVED_REQUEST_ID
            ),
            &d::request_detail_second(),
        )?,
        Route::get_ok("/api/admin/audit", &d::audit_events())?,
        Route::get_ok("/api/admin/request-captures/stats", &d::capture_stats())?,
        Route::post_ok("/api/admin/request-captures/search", &d::capture_search())?,
        Route::get_ok(
            format!("/api/admin/request-captures/{}", d::SAMPLE_REQUEST_ID),
            &d::capture_detail(),
        )?,
        Route::get_ok(
            format!(
                "/api/admin/request-captures/{}",
                d::SAMPLE_ARCHIVED_REQUEST_ID
            ),
            &d::capture_archived_detail(),
        )?,
        Route::get_ok("/api/admin/keys", &d::keys_page())?,
        Route::get_ok(
            format!("/api/admin/keys/{}", d::SAMPLE_KEY_ID),
            &d::key_info(),
        )?,
        Route::get_ok("/api/admin/teams", &d::teams_page())?,
        Route::get_ok(
            format!("/api/admin/teams/{}", d::SAMPLE_TEAM_ID),
            &d::team_detail(),
        )?,
        Route::get_ok("/api/admin/users", &d::users_page())?,
        Route::get_ok(
            format!("/api/admin/users/{}", d::SAMPLE_USER_ID),
            &d::user_detail(),
        )?,
        Route::get_ok("/api/admin/budgets", &d::budgets_page())?,
        Route::get_ok(
            format!("/api/admin/budgets/{}", d::SAMPLE_BUDGET_ID),
            &d::budget_detail(),
        )?,
        Route::get_ok("/api/admin/records/budget_alerts", &d::budget_alerts())?,
        Route::get_ok("/api/admin/records/models", &models)?,
        Route::get_ok("/api/admin/model-presets", &d::model_presets())?,
        Route::get_ok("/api/admin/records/providers", &providers)?,
        Route::get_ok("/api/admin/provider-catalog", &d::provider_catalog())?,
        Route::get_ok("/api/admin/records/pools", &pools)?,
        Route::get_ok("/api/admin/records/policies", &policies)?,
        Route::get_ok("/api/admin/records/subscriptions", &subscriptions)?,
        Route::get_ok("/api/admin/subscriptions/status", &d::subscription_status())?,
        Route::post_ok(
            "/api/admin/subscriptions/connect",
            &d::subscription_connect(),
        )?,
        Route::get_ok("/api/admin/records/settings", &d::gateway_settings())?,
    ];
    for model in &models {
        routes.push(Route::get_ok(
            format!("/api/admin/records/models/{}", model.id),
            model,
        )?);
    }
    for provider in &providers {
        routes.push(Route::get_ok(
            format!("/api/admin/records/providers/{}", provider.id),
            provider,
        )?);
        routes.push(Route::get_ok(
            format!("/api/admin/providers/{}/credential", provider.id),
            &d::provider_credential(),
        )?);
        routes.push(Route::get_ok(
            format!("/api/admin/providers/{}/models", provider.id),
            &d::provider_models(),
        )?);
    }
    for pool in &pools {
        routes.push(Route::get_ok(
            format!("/api/admin/records/pools/{}", pool.id),
            pool,
        )?);
        routes.push(Route::get_ok(
            format!("/api/admin/pools/{}/preview", pool.id),
            &d::pool_preview(),
        )?);
    }
    for policy in &policies {
        routes.push(Route::get_ok(
            format!("/api/admin/records/policies/{}", policy.id),
            policy,
        )?);
    }
    for sub in &subscriptions {
        routes.push(Route::get_ok(
            format!("/api/admin/records/subscriptions/{}", sub.id),
            sub,
        )?);
    }
    routes.extend(super::interactions::default_routes()?);
    Ok(build(
        "Signed-in gateway admin with populated directory, gateway, and observability data",
        routes,
    ))
}
