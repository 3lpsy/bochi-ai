use bochi_ai_wire_usage::SpendReportData;

use super::auth::unauthenticated_with_status;
use super::populated::{build, populated};
use super::states::PROTECTED_GETS;
use crate::data as d;
use crate::schema::{Route, Scenario};

/// Extra interaction, mutation, SSE, and 404 routes layered onto the `default` scenario.
pub(crate) fn default_routes() -> Result<Vec<Route>, serde_json::Error> {
    Ok(vec![
        Route::get_ok(
            format!(
                "/api/admin/records/requests/{}",
                d::SAMPLE_FAILED_REQUEST_ID
            ),
            &d::failed_request_detail(),
        )?,
        Route::post_ok(
            format!(
                "/api/admin/request-captures/{}/restore",
                d::SAMPLE_ARCHIVED_REQUEST_ID
            ),
            &d::capture_restored_detail(),
        )?,
        Route::post_ok("/api/admin/keys", &d::issued_virtual_key())?,
        Route::post_ok(
            format!("/api/admin/keys/{}/rotate", d::SAMPLE_KEY_ID),
            &d::rotated_virtual_key(),
        )?,
        Route::get_ok(
            format!("/api/admin/keys/{}", d::SAMPLE_REVOKED_KEY_ID),
            &d::revoked_key_info(),
        )?,
        Route::post_ok(
            "/api/admin/providers/anthropic/test",
            &d::provider_connection_ok(),
        )?,
        Route::delete_in_use(
            "/api/admin/records/providers/anthropic",
            "Provider anthropic is still used by model claude-sonnet-5-5.",
            vec!["model claude-sonnet-5-5".to_owned()],
        )?,
        Route::get_ok(
            format!(
                "/api/admin/records/subscriptions/{}",
                d::SAMPLE_UNPOOLED_ACCOUNT_ID
            ),
            &d::unpooled_subscription(),
        )?,
        Route::get_ok(
            format!("/api/admin/records/pools/{}", d::SAMPLE_EMPTY_POOL_ID),
            &d::empty_pool(),
        )?,
        Route::get_ok(
            format!("/api/admin/pools/{}/preview", d::SAMPLE_EMPTY_POOL_ID),
            &d::empty_pool_preview(),
        )?,
        Route::get_ok(
            "/api/admin/subscriptions/connect/connect-state-fixture-01",
            &d::subscription_connect_pending(),
        )?,
        Route::post_ok(
            "/api/admin/subscriptions/connect/connect-state-fixture-01/callback",
            &d::subscription_reauth_plan_changed(),
        )?,
        Route::put_ok(
            "/api/admin/records/subscriptions/claude-max-ada",
            &d::subscription_edit_plan_changed(),
        )?,
        Route::post_text(
            "/api/admin/playground/claude-opus-5-5",
            "text/event-stream",
            d::playground_chat_sse(),
        )
        .with_body_contains("\"stream\":true")
        .with_header("x-request-id", d::SAMPLE_REQUEST_ID),
        Route::post_ok(
            "/api/admin/playground/claude-opus-5-5",
            &d::playground_chat_json(),
        )?
        .with_header("x-request-id", d::SAMPLE_REQUEST_ID),
        Route::post_error(
            "/api/admin/playground/claude-sonnet-5-5",
            502,
            "Upstream provider returned HTTP 502 Bad Gateway.",
        )?,
        Route::get_error(
            "/api/admin/records/models/unknown-model",
            404,
            "Model not found.",
        )?,
        Route::get_error(
            "/api/admin/records/providers/unknown-provider",
            404,
            "Provider not found.",
        )?,
        Route::get_error(
            "/api/admin/providers/unknown-provider/credential",
            404,
            "Provider not found.",
        )?,
        Route::get_error(
            "/api/admin/records/subscriptions/unknown-sub",
            404,
            "Subscription not found.",
        )?,
        Route::get_error(
            "/api/admin/records/pools/unknown-pool",
            404,
            "Pool not found.",
        )?,
        Route::get_error("/api/admin/keys/unknown-key", 404, "Key not found.")?,
        Route::get_error("/api/admin/teams/unknown-team", 404, "Team not found.")?,
        Route::get_error("/api/admin/users/unknown-user", 404, "User not found.")?,
        Route::get_error(
            "/api/admin/budgets/unknown-budget",
            404,
            "Budget not found.",
        )?,
        Route::get_error(
            "/api/admin/records/policies/unknown-team",
            404,
            "Policy not found.",
        )?,
    ])
}

/// Fresh install with bootstrap required and OIDC not yet configured.
pub(crate) fn bootstrap_fresh() -> Result<Scenario, serde_json::Error> {
    unauthenticated_with_status(
        "Fresh install bootstrap checklist before OIDC is enabled",
        &d::bootstrap_fresh_auth_status(),
    )
}

/// Signed-in team admin whose team has no recorded spend requests yet.
pub(crate) fn team_admin_empty() -> Result<Scenario, serde_json::Error> {
    let msg = "Gateway administrator access is required.";
    let empty_spend = SpendReportData {
        items: Vec::new(),
        total: 0,
        page: 1,
        page_size: 50,
    };
    let mut routes = vec![
        Route::get_ok("/api/session", &d::team_admin_session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::get_ok("/api/spend", &empty_spend)?,
        Route::post_error("/api/admin/request-captures/search", 403, msg)?,
    ];
    for path in PROTECTED_GETS {
        if *path != "/api/spend" {
            routes.push(Route::get_error(*path, 403, msg)?);
        }
    }
    Ok(build(
        "Signed-in team admin viewing My access with no team requests yet",
        routes,
    ))
}

/// Populated admin scenario where the Claude subscription provider is disabled.
pub(crate) fn disabled_provider() -> Result<Scenario, serde_json::Error> {
    let mut scenario = populated()?;
    scenario.description =
        "Populated admin scenario with the Claude subscription provider disabled".to_owned();
    let mut providers = d::providers();
    for provider in &mut providers {
        if provider.id == "claude-subscription" {
            provider.data.enabled = false;
        }
    }
    let disabled_list = serde_json::to_value(&providers)?;
    let disabled_one = providers
        .iter()
        .find(|p| p.id == "claude-subscription")
        .map(serde_json::to_value)
        .transpose()?;
    for route in &mut scenario.routes {
        if route.method == "GET" && route.path == "/api/admin/records/providers" {
            route.body = disabled_list.clone();
        } else if route.method == "GET"
            && route.path == "/api/admin/records/providers/claude-subscription"
            && let Some(ref value) = disabled_one
        {
            route.body = value.clone();
        }
    }
    Ok(scenario)
}

/// Populated admin scenario where budget charge preview reports a refused charge.
pub(crate) fn budget_refused() -> Result<Scenario, serde_json::Error> {
    let mut scenario = populated()?;
    scenario.description =
        "Populated admin scenario where /api/admin/budget-preview refuses the charge".to_owned();
    let refused = serde_json::to_value(d::budget_preview_refused())?;
    for route in &mut scenario.routes {
        if route.method == "GET" && route.path == "/api/admin/budget-preview" {
            route.body = refused.clone();
        }
    }
    Ok(scenario)
}
