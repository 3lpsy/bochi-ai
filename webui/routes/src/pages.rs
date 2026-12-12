use super::route_query::RouteQuery;
use dioxus::prelude::*;

#[component]
pub(super) fn SignInPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_page_signin::SignIn { key: "{query}" } }
}

#[component]
pub(super) fn RecoveryPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_page_signin::Recovery { key: "{query}" } }
}

#[component]
pub(super) fn OverviewPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_overview::Overview {} }
}

#[component]
pub(super) fn PlaygroundPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_playground::Playground {} }
}

#[component]
pub(super) fn OidcPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_oidc::Oidc {} }
}

#[component]
pub(super) fn UsagePage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_observability::Usage {} }
}

#[component]
pub(super) fn AuditPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_observability::Audit {} }
}

#[component]
pub(super) fn SettingsPage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_gateway::Settings {} }
}

#[component]
pub(super) fn ReferencePage(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_reference::Reference {} }
}

#[component]
pub(super) fn ProviderPreset(preset: String, query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_providers::ProviderNew { key: "{preset}", preset } }
}

#[component]
pub(super) fn ModelPreset(preset: String, query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_models::ModelForm { key: "{preset}", preset } }
}
