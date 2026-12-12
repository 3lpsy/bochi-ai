use bochi_ai_wire_audit::AuditEventListData;
use bochi_ai_wire_directory::native::{BudgetRowData, DirectoryPageData, TeamRowData, UserData};
use bochi_ai_wire_keys::native::{VirtualKeyInfoData, VirtualKeyIssuedData, VirtualKeyRowData};
use bochi_ai_wire_meta::{ErrorResponse, RecordData};
use bochi_ai_wire_models::{ModelDeploymentData, ModelPresetData};
use bochi_ai_wire_policy::{GatewaySettingsData, TeamPolicyData};
use bochi_ai_wire_pools::{PoolPreviewData, SubscriptionPoolData};
use bochi_ai_wire_providers::{
    ProviderCatalogEntryData, ProviderConnectionTestData, ProviderData, ProviderModelsData,
};
use bochi_ai_wire_request_captures::{
    RequestCaptureDetailData, RequestCaptureListData, RequestCaptureStorageData,
};
use bochi_ai_wire_rum::BrowserRumConfigData;
use bochi_ai_wire_session::{
    AuthStatusData, ConsoleRole, ConsoleSessionData, OidcIssuerConfigData, OidcMappingPreviewData,
};
use bochi_ai_wire_subscriptions::{
    SubscriptionAccountData, SubscriptionAccountSavedData, SubscriptionConnectData,
    SubscriptionConnectStatusData, SubscriptionConnectedData, SubscriptionStatusData,
};
use bochi_ai_wire_usage::{
    BudgetPreviewData, RequestLogDetailData, RequestLogListData, SpendReportData,
    TrafficOverviewData, UsageReportData,
};
use serde::de::DeserializeOwned;

use crate::data::{
    SAMPLE_ARCHIVED_REQUEST_ID, SAMPLE_CONVERSATION_ID, SAMPLE_EMPTY_POOL_ID,
    SAMPLE_FAILED_REQUEST_ID, SAMPLE_KEY_ID, SAMPLE_POOL_ID, SAMPLE_PROVIDER_ID, SAMPLE_REQUEST_ID,
    SAMPLE_REVOKED_KEY_ID, SAMPLE_UNPOOLED_ACCOUNT_ID,
};
use crate::{FixtureBundle, Route, SCHEMA_VERSION, Scenario, bundle, scenario, scenario_names};

fn find_route<'a>(entry: &'a Scenario, path: &str) -> &'a Route {
    entry
        .routes
        .iter()
        .find(|route| route.path == path && route.body_contains.is_none())
        .or_else(|| entry.routes.iter().find(|route| route.path == path))
        .unwrap_or_else(|| panic!("missing route {path}"))
}

fn find_method_route<'a>(entry: &'a Scenario, method: &str, path: &str) -> &'a Route {
    entry
        .routes
        .iter()
        .find(|route| route.method == method && route.path == path && route.body_contains.is_none())
        .unwrap_or_else(|| panic!("missing route {method} {path}"))
}

fn decode<T: DeserializeOwned>(entry: &Scenario, path: &str) -> T {
    let route = find_route(entry, path);
    assert_eq!(route.status, 200, "{path} should be 200");
    serde_json::from_value(route.body.clone()).unwrap_or_else(|err| panic!("decode {path}: {err}"))
}

fn decode_method<T: DeserializeOwned>(entry: &Scenario, method: &str, path: &str) -> T {
    let route = find_method_route(entry, method, path);
    assert_eq!(route.status, 200, "{method} {path} should be 200");
    serde_json::from_value(route.body.clone())
        .unwrap_or_else(|err| panic!("decode {method} {path}: {err}"))
}

#[test]
fn bundle_serializes_and_round_trips() {
    let built = bundle().expect("bundle builds");
    assert_eq!(built.schema_version, SCHEMA_VERSION);
    assert_eq!(built.base_path, "/");
    assert_eq!(built.scenarios.len(), scenario_names().len());

    let encoded = serde_json::to_string(&built).expect("bundle serializes");
    let decoded: FixtureBundle = serde_json::from_str(&encoded).expect("bundle deserializes");
    assert_eq!(decoded, built);
}

#[test]
fn all_scenarios_cover_core_routes_with_leading_slashes() {
    let required = [
        "/api/session",
        "/api/auth/status",
        "/api/admin/rum-config",
        "/api/auth/config",
        "/api/admin/overview",
        "/api/admin/usage",
        "/api/spend",
        "/api/admin/requests",
        "/api/admin/audit",
        "/api/admin/request-captures/stats",
        "/api/admin/request-captures/search",
        "/api/admin/keys",
        "/api/admin/teams",
        "/api/admin/users",
        "/api/admin/budgets",
        "/api/admin/records/models",
        "/api/admin/records/providers",
        "/api/admin/records/pools",
        "/api/admin/records/policies",
        "/api/admin/records/subscriptions",
        "/api/admin/subscriptions/status",
        "/api/admin/records/settings",
    ];
    for name in scenario_names() {
        let entry = scenario(name)
            .expect("scenario builds")
            .unwrap_or_else(|| panic!("missing scenario {name}"));
        assert!(!entry.description.is_empty());
        assert!(entry.clock_epoch_ms > 0);
        for route in &entry.routes {
            assert!(
                route.path.starts_with('/'),
                "scenario {name} route '{}' must start with '/'",
                route.path
            );
            assert!(
                matches!(
                    route.method.as_str(),
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE"
                ),
                "unexpected method {}",
                route.method
            );
        }
        for path in required {
            let _ = find_route(&entry, path);
        }
    }
}

#[test]
fn default_scenario_decodes_into_real_wire_dtos() {
    let entry = scenario("default").expect("builds").expect("present");

    let session: ConsoleSessionData = decode(&entry, "/api/session");
    assert_eq!(session.role, ConsoleRole::GatewayAdmin);
    let auth: AuthStatusData = decode(&entry, "/api/auth/status");
    assert!(auth.oidc_enabled);
    let rum: BrowserRumConfigData = decode(&entry, "/api/admin/rum-config");
    assert!(rum.rum.is_none());
    let oidc: OidcIssuerConfigData = decode(&entry, "/api/auth/config");
    assert!(oidc.enabled);
    let mapping: OidcMappingPreviewData = decode(&entry, "/api/auth/mapping-preview");
    assert!(mapping.matched);

    let overview: TrafficOverviewData = decode(&entry, "/api/admin/overview");
    assert_eq!(overview.requests, 1_284);
    let usage: UsageReportData = decode(&entry, "/api/admin/usage");
    assert!(!usage.rows.is_empty());
    let spend: SpendReportData = decode(&entry, "/api/spend");
    assert!(!spend.items.is_empty());
    let preview: BudgetPreviewData = decode(&entry, "/api/admin/budget-preview");
    assert!(preview.allowed);
    let requests: RequestLogListData = decode(&entry, "/api/admin/requests");
    assert!(!requests.items.is_empty());
    let _: RecordData<RequestLogDetailData> = decode(
        &entry,
        &format!("/api/admin/records/requests/{SAMPLE_REQUEST_ID}"),
    );
    let _: RecordData<RequestLogDetailData> = decode(
        &entry,
        &format!("/api/admin/records/requests/{SAMPLE_ARCHIVED_REQUEST_ID}"),
    );
    let audit: AuditEventListData = decode(&entry, "/api/admin/audit");
    assert!(!audit.items.is_empty());
    let _: RequestCaptureStorageData = decode(&entry, "/api/admin/request-captures/stats");
    let captures: RequestCaptureListData = decode(&entry, "/api/admin/request-captures/search");
    assert_eq!(captures.items.len(), 2);
    assert_eq!(
        captures.items[0].conversation_id.as_deref(),
        Some(SAMPLE_CONVERSATION_ID)
    );
    let active_capture: RequestCaptureDetailData = decode(
        &entry,
        &format!("/api/admin/request-captures/{SAMPLE_REQUEST_ID}"),
    );
    assert!(active_capture.content.is_some());
    let archived_capture: RequestCaptureDetailData = decode(
        &entry,
        &format!("/api/admin/request-captures/{SAMPLE_ARCHIVED_REQUEST_ID}"),
    );
    assert!(archived_capture.summary.archived);
    assert!(archived_capture.content.is_none());

    let keys: DirectoryPageData<VirtualKeyRowData> = decode(&entry, "/api/admin/keys");
    assert_eq!(keys.items.len(), 3);
    let _: VirtualKeyInfoData = decode(&entry, &format!("/api/admin/keys/{SAMPLE_KEY_ID}"));
    let teams: DirectoryPageData<TeamRowData> = decode(&entry, "/api/admin/teams");
    assert_eq!(teams.items.len(), 3);
    let users: DirectoryPageData<UserData> = decode(&entry, "/api/admin/users");
    assert_eq!(users.items.len(), 5);
    assert!(users.items.iter().any(|u| u.data.team_id.is_none()));
    let budgets: DirectoryPageData<BudgetRowData> = decode(&entry, "/api/admin/budgets");
    assert_eq!(budgets.items.len(), 3);
    let alerts: Vec<RecordData> = decode(&entry, "/api/admin/records/budget_alerts");
    assert_eq!(alerts[0].data["scope"], "team");
    assert_eq!(alerts[0].data["month"], "2026-12");

    let models: Vec<ModelDeploymentData> = decode(&entry, "/api/admin/records/models");
    assert_eq!(models.len(), 3);
    let _: Vec<ModelPresetData> = decode(&entry, "/api/admin/model-presets");
    let providers: Vec<ProviderData> = decode(&entry, "/api/admin/records/providers");
    assert_eq!(providers.len(), 4);
    let _: ProviderData = decode(&entry, "/api/admin/records/providers/claude-subscription");
    let _: ProviderModelsData = decode(
        &entry,
        &format!("/api/admin/providers/{SAMPLE_PROVIDER_ID}/models"),
    );
    let catalog: Vec<ProviderCatalogEntryData> = decode(&entry, "/api/admin/provider-catalog");
    assert!(
        catalog
            .iter()
            .any(|c| c.id == "claude" && c.sign_in.is_some())
    );
    let pools: Vec<SubscriptionPoolData> = decode(&entry, "/api/admin/records/pools");
    assert_eq!(pools.len(), 2);
    let _: PoolPreviewData = decode(
        &entry,
        &format!("/api/admin/pools/{SAMPLE_POOL_ID}/preview"),
    );
    let policies: Vec<TeamPolicyData> = decode(&entry, "/api/admin/records/policies");
    assert_eq!(policies.len(), 2);
    let subs: Vec<SubscriptionAccountData> = decode(&entry, "/api/admin/records/subscriptions");
    assert_eq!(subs.len(), 3);
    let statuses: Vec<SubscriptionStatusData> = decode(&entry, "/api/admin/subscriptions/status");
    assert_eq!(statuses.len(), 2);
    let connect: SubscriptionConnectData = decode(&entry, "/api/admin/subscriptions/connect");
    assert_eq!(connect.provider, "claude-subscription");
    let settings: Vec<GatewaySettingsData> = decode(&entry, "/api/admin/records/settings");
    assert_eq!(settings.len(), 1);
    assert_eq!(settings[0].id, "gateway");

    let failed_req: RecordData<RequestLogDetailData> = decode(
        &entry,
        &format!("/api/admin/records/requests/{SAMPLE_FAILED_REQUEST_ID}"),
    );
    assert_eq!(failed_req.data.status, Some(429));
    let restored: RequestCaptureDetailData = decode_method(
        &entry,
        "POST",
        &format!("/api/admin/request-captures/{SAMPLE_ARCHIVED_REQUEST_ID}/restore"),
    );
    assert!(!restored.summary.archived && restored.content.is_some());
    let issued: VirtualKeyIssuedData = decode_method(&entry, "POST", "/api/admin/keys");
    assert!(!issued.secret.is_empty());
    let rotated: VirtualKeyIssuedData = decode_method(
        &entry,
        "POST",
        &format!("/api/admin/keys/{SAMPLE_KEY_ID}/rotate"),
    );
    assert!(!rotated.secret.is_empty());
    let revoked: VirtualKeyInfoData =
        decode(&entry, &format!("/api/admin/keys/{SAMPLE_REVOKED_KEY_ID}"));
    assert!(revoked.data.revoked);
    let _: ProviderConnectionTestData =
        decode_method(&entry, "POST", "/api/admin/providers/anthropic/test");
    let in_use = find_method_route(&entry, "DELETE", "/api/admin/records/providers/anthropic");
    assert_eq!(in_use.status, 409);
    let in_use_err: ErrorResponse<String> =
        serde_json::from_value(in_use.body.clone()).expect("in_use error");
    assert!(!in_use_err.error.blocked_by.is_empty());
    let _: SubscriptionAccountData = decode(
        &entry,
        &format!("/api/admin/records/subscriptions/{SAMPLE_UNPOOLED_ACCOUNT_ID}"),
    );
    let _: SubscriptionPoolData = decode(
        &entry,
        &format!("/api/admin/records/pools/{SAMPLE_EMPTY_POOL_ID}"),
    );
    let empty_preview: PoolPreviewData = decode(
        &entry,
        &format!("/api/admin/pools/{SAMPLE_EMPTY_POOL_ID}/preview"),
    );
    assert!(empty_preview.account.is_none());
    let _: SubscriptionConnectStatusData = decode(
        &entry,
        "/api/admin/subscriptions/connect/connect-state-fixture-01",
    );
    let reauth: SubscriptionConnectedData = decode_method(
        &entry,
        "POST",
        "/api/admin/subscriptions/connect/connect-state-fixture-01/callback",
    );
    assert!(reauth.previous_plan.is_some());
    let saved_sub: SubscriptionAccountSavedData = decode_method(
        &entry,
        "PUT",
        "/api/admin/records/subscriptions/claude-max-ada",
    );
    assert!(!saved_sub.pool_moves.is_empty());
}

#[test]
fn empty_auth_role_and_error_scenarios_match_contracts() {
    let empty = scenario("empty").expect("builds").expect("present");
    let keys: DirectoryPageData<VirtualKeyRowData> = decode(&empty, "/api/admin/keys");
    assert!(keys.items.is_empty());
    let overview: TrafficOverviewData = decode(&empty, "/api/admin/overview");
    assert_eq!(overview.requests, 0);

    let signed_out = scenario("signed-out").expect("builds").expect("present");
    let auth: AuthStatusData = decode(&signed_out, "/api/auth/status");
    assert!(auth.oidc_enabled && !auth.bootstrap_required);
    let session_route = find_route(&signed_out, "/api/session");
    assert_eq!(session_route.status, 401);
    let err: ErrorResponse<String> =
        serde_json::from_value(session_route.body.clone()).expect("error envelope");
    assert!(!err.error.message.is_empty());

    let bootstrap = scenario("bootstrap").expect("builds").expect("present");
    let boot_auth: AuthStatusData = decode(&bootstrap, "/api/auth/status");
    assert!(boot_auth.bootstrap_required);

    let disabled = scenario("oidc-disabled").expect("builds").expect("present");
    let disabled_auth: AuthStatusData = decode(&disabled, "/api/auth/status");
    assert!(!disabled_auth.oidc_enabled);

    let auth_err = scenario("auth-error").expect("builds").expect("present");
    assert_eq!(find_route(&auth_err, "/api/auth/status").status, 503);

    let session_err = scenario("session-error").expect("builds").expect("present");
    assert_eq!(find_route(&session_err, "/api/session").status, 503);

    let err_scenario = scenario("error").expect("builds").expect("present");
    let _: ConsoleSessionData = decode(&err_scenario, "/api/session");
    let overview_route = find_route(&err_scenario, "/api/admin/overview");
    assert_eq!(overview_route.status, 503);
    let err: ErrorResponse<String> =
        serde_json::from_value(overview_route.body.clone()).expect("error envelope");
    assert!(!err.error.message.is_empty());

    let member = scenario("member").expect("builds").expect("present");
    let member_session: ConsoleSessionData = decode(&member, "/api/session");
    assert_eq!(member_session.role, ConsoleRole::Member);

    let team_admin = scenario("team-admin").expect("builds").expect("present");
    let ta_session: ConsoleSessionData = decode(&team_admin, "/api/session");
    assert_eq!(ta_session.role, ConsoleRole::TeamAdmin);
    let _: SpendReportData = decode(&team_admin, "/api/spend");

    let boot_fresh = scenario("bootstrap-fresh")
        .expect("builds")
        .expect("present");
    let boot_fresh_auth: AuthStatusData = decode(&boot_fresh, "/api/auth/status");
    assert!(boot_fresh_auth.bootstrap_required && !boot_fresh_auth.oidc_enabled);

    let ta_empty = scenario("team-admin-empty")
        .expect("builds")
        .expect("present");
    let empty_spend: SpendReportData = decode(&ta_empty, "/api/spend");
    assert!(empty_spend.items.is_empty());

    let disabled_prov = scenario("disabled-provider")
        .expect("builds")
        .expect("present");
    let disabled_list: Vec<ProviderData> = decode(&disabled_prov, "/api/admin/records/providers");
    assert!(
        disabled_list
            .iter()
            .any(|p| p.id == "claude-subscription" && !p.data.enabled)
    );

    let refused = scenario("budget-refused")
        .expect("builds")
        .expect("present");
    let preview: BudgetPreviewData = decode(&refused, "/api/admin/budget-preview");
    assert!(!preview.allowed);

    assert!(scenario("nonexistent").expect("ok").is_none());
}
