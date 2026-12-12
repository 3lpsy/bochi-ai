use std::collections::BTreeMap;

use bochi_ai_wire_audit::AuditEventListData;
use bochi_ai_wire_directory::native::{BudgetRowData, DirectoryPageData, TeamRowData, UserData};
use bochi_ai_wire_keys::native::VirtualKeyRowData;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_models::ModelDeploymentData;
use bochi_ai_wire_policy::{GatewaySettingsData, TeamPolicyData};
use bochi_ai_wire_pools::SubscriptionPoolData;
use bochi_ai_wire_providers::ProviderData;
use bochi_ai_wire_request_captures::{RequestCaptureListData, RequestCaptureStorageData};
use bochi_ai_wire_session::OidcIssuerConfigData;
use bochi_ai_wire_subscriptions::{SubscriptionAccountData, SubscriptionStatusData};
use bochi_ai_wire_usage::{
    RequestLogListData, RequestLogTotalsData, SpendReportData, TrafficOverviewData, UsageReportData,
};

use super::auth;
use super::interactions;
use super::populated::{build, populated};
use crate::data as d;
use crate::schema::{FixtureBundle, Route, SCHEMA_VERSION, Scenario};

const NAMES: &[&str] = &[
    "default",
    "empty",
    "signed-out",
    "bootstrap",
    "bootstrap-fresh",
    "oidc-disabled",
    "auth-error",
    "session-error",
    "error",
    "member",
    "team-admin",
    "team-admin-empty",
    "disabled-provider",
    "budget-refused",
];

pub(crate) const PROTECTED_GETS: &[&str] = &[
    "/api/auth/config",
    "/api/admin/overview",
    "/api/admin/usage",
    "/api/spend",
    "/api/admin/requests",
    "/api/admin/audit",
    "/api/admin/request-captures/stats",
    "/api/admin/keys",
    "/api/admin/teams",
    "/api/admin/users",
    "/api/admin/budgets",
    "/api/admin/records/budget_alerts",
    "/api/admin/records/models",
    "/api/admin/model-presets",
    "/api/admin/records/providers",
    "/api/admin/provider-catalog",
    "/api/admin/records/pools",
    "/api/admin/records/policies",
    "/api/admin/records/subscriptions",
    "/api/admin/subscriptions/status",
    "/api/admin/records/settings",
];

/// Returns all available scenario names in stable order.
#[must_use]
pub fn scenario_names() -> &'static [&'static str] {
    NAMES
}

/// Builds a single named scenario, or `Ok(None)` when `name` is unknown.
pub fn scenario(name: &str) -> Result<Option<Scenario>, serde_json::Error> {
    match name {
        "default" => populated().map(Some),
        "empty" => empty().map(Some),
        "signed-out" => auth::signed_out().map(Some),
        "bootstrap" => auth::bootstrap().map(Some),
        "bootstrap-fresh" => interactions::bootstrap_fresh().map(Some),
        "oidc-disabled" => auth::oidc_disabled().map(Some),
        "auth-error" => auth::auth_error().map(Some),
        "session-error" => auth::session_error().map(Some),
        "error" => error().map(Some),
        "member" => auth::member().map(Some),
        "team-admin" => auth::team_admin().map(Some),
        "team-admin-empty" => interactions::team_admin_empty().map(Some),
        "disabled-provider" => interactions::disabled_provider().map(Some),
        "budget-refused" => interactions::budget_refused().map(Some),
        _ => Ok(None),
    }
}

/// Builds the full schema v1 fixture bundle containing every scenario.
pub fn bundle() -> Result<FixtureBundle, serde_json::Error> {
    let mut scenarios = BTreeMap::new();
    for name in NAMES {
        if let Some(entry) = scenario(name)? {
            scenarios.insert((*name).to_owned(), entry);
        }
    }
    Ok(FixtureBundle {
        schema_version: SCHEMA_VERSION,
        base_path: "/".to_owned(),
        scenarios,
    })
}

fn empty_page<T>() -> DirectoryPageData<T> {
    DirectoryPageData {
        items: Vec::new(),
        page: 1,
        page_size: 50,
        total: 0,
    }
}

fn empty() -> Result<Scenario, serde_json::Error> {
    let zero_overview = TrafficOverviewData {
        requests: 0,
        successful: 0,
        input_tokens: 0,
        output_tokens: 0,
        spend_micros: 0,
        accounts: 0,
        bucket_minutes: 60,
        history: Vec::new(),
        recent_requests: Vec::new(),
    };
    let empty_spend = SpendReportData {
        items: Vec::new(),
        total: 0,
        page: 1,
        page_size: 50,
    };
    let empty_requests = RequestLogListData {
        items: Vec::new(),
        total: 0,
        page: 1,
        page_size: 50,
        totals: RequestLogTotalsData::default(),
    };
    let empty_audit = AuditEventListData {
        items: Vec::new(),
        next_cursor: None,
        total: 0,
    };
    let empty_captures = RequestCaptureListData {
        items: Vec::new(),
        next: None,
    };
    let routes = vec![
        Route::get_ok("/api/session", &d::session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::get_ok("/api/auth/config", &OidcIssuerConfigData::default())?,
        Route::get_ok("/api/admin/overview", &zero_overview)?,
        Route::get_ok("/api/admin/usage", &UsageReportData { rows: Vec::new() })?,
        Route::get_ok("/api/spend", &empty_spend)?,
        Route::get_ok("/api/admin/requests", &empty_requests)?,
        Route::get_ok("/api/admin/audit", &empty_audit)?,
        Route::get_ok(
            "/api/admin/request-captures/stats",
            &RequestCaptureStorageData::default(),
        )?,
        Route::post_ok("/api/admin/request-captures/search", &empty_captures)?,
        Route::get_ok("/api/admin/keys", &empty_page::<VirtualKeyRowData>())?,
        Route::get_ok("/api/admin/teams", &empty_page::<TeamRowData>())?,
        Route::get_ok("/api/admin/users", &empty_page::<UserData>())?,
        Route::get_ok("/api/admin/budgets", &empty_page::<BudgetRowData>())?,
        Route::get_ok(
            "/api/admin/records/budget_alerts",
            &Vec::<RecordData>::new(),
        )?,
        Route::get_ok(
            "/api/admin/records/models",
            &Vec::<ModelDeploymentData>::new(),
        )?,
        Route::get_ok("/api/admin/model-presets", &d::model_presets())?,
        Route::get_ok("/api/admin/records/providers", &Vec::<ProviderData>::new())?,
        Route::get_ok("/api/admin/provider-catalog", &d::provider_catalog())?,
        Route::get_ok(
            "/api/admin/records/pools",
            &Vec::<SubscriptionPoolData>::new(),
        )?,
        Route::get_ok("/api/admin/records/policies", &Vec::<TeamPolicyData>::new())?,
        Route::get_ok(
            "/api/admin/records/subscriptions",
            &Vec::<SubscriptionAccountData>::new(),
        )?,
        Route::get_ok(
            "/api/admin/subscriptions/status",
            &Vec::<SubscriptionStatusData>::new(),
        )?,
        Route::get_ok(
            "/api/admin/records/settings",
            &Vec::<GatewaySettingsData>::new(),
        )?,
    ];
    Ok(build(
        "Signed-in gateway admin with empty collections and zeroed usage",
        routes,
    ))
}

fn error() -> Result<Scenario, serde_json::Error> {
    let msg = "The gateway store is temporarily unavailable.";
    let mut routes = vec![
        Route::get_ok("/api/session", &d::session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::post_error("/api/admin/request-captures/search", 503, msg)?,
    ];
    for path in PROTECTED_GETS {
        routes.push(Route::get_error(*path, 503, msg)?);
    }
    Ok(build(
        "Session loads while console data endpoints return 503 unavailable",
        routes,
    ))
}
