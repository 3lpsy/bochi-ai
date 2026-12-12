use super::pages::{
    AuditPage, ModelPreset, OidcPage, OverviewPage, PlaygroundPage, ProviderPreset, RecoveryPage,
    ReferencePage, SettingsPage, SignInPage, UsagePage,
};
use super::route_query::RouteQuery;
use bochi_ai_webui_page_app::Console;
use bochi_ai_webui_paths::{Page, Resource};
use bochi_ai_webui_view_budgets::Budgets;
use bochi_ai_webui_view_keys::Keys;
use bochi_ai_webui_view_models::Models;
use bochi_ai_webui_view_observability::Requests;
use bochi_ai_webui_view_policies::Policies;
use bochi_ai_webui_view_pools::Pools;
use bochi_ai_webui_view_providers::Providers;
use bochi_ai_webui_view_quotas::Quotas;
use bochi_ai_webui_view_subscriptions::Subscriptions;
use bochi_ai_webui_view_teams::Teams;
use bochi_ai_webui_view_users::Users;
use dioxus::prelude::*;

// Static pages match before the resource patterns, so `/usage` never parses as a resource.
#[derive(Clone, PartialEq, Routable)]
pub enum Route {
    #[route("/signin?:..query")]
    SignInPage { query: RouteQuery },
    #[route("/signin/recovery?:..query")]
    RecoveryPage { query: RouteQuery },
    #[layout(Guard)]
    #[route("/?:..query")]
    OverviewPage { query: RouteQuery },
    #[route("/playground?:..query")]
    PlaygroundPage { query: RouteQuery },
    #[route("/oidc?:..query")]
    OidcPage { query: RouteQuery },
    #[route("/usage?:..query")]
    UsagePage { query: RouteQuery },
    #[route("/audit?:..query")]
    AuditPage { query: RouteQuery },
    #[route("/settings?:..query")]
    SettingsPage { query: RouteQuery },
    #[route("/reference?:..query")]
    ReferencePage { query: RouteQuery },
    #[layout(CaptureWorkspace)]
    #[route("/requests/full?:..query")]
    FullRequests { query: RouteQuery },
    #[route("/requests/conversations/:id?:..query")]
    Conversation { id: String, query: RouteQuery },
    #[end_layout]
    #[route("/requests?:..query")]
    RequestList { query: RouteQuery },
    #[route("/models/new/:preset?:..query")]
    ModelPreset { preset: String, query: RouteQuery },
    #[route("/providers/new/:preset?:..query")]
    ProviderPreset { preset: String, query: RouteQuery },
    #[route("/:resource?:..query")]
    List {
        resource: Resource,
        query: RouteQuery,
    },
    #[route("/:resource/new?:..query")]
    Create {
        resource: Resource,
        query: RouteQuery,
    },
    #[route("/:resource/:id?:..query")]
    Detail {
        resource: Resource,
        id: String,
        query: RouteQuery,
    },
    #[route("/:resource/:id/edit?:..query")]
    Edit {
        resource: Resource,
        id: String,
        query: RouteQuery,
    },
    #[route("/:..segments")]
    Missing { segments: Vec<String> },
}

#[component]
fn Guard() -> Element {
    let route = use_route::<Route>().to_string();
    let path = route.split('?').next().unwrap_or(&route).to_owned();
    rsx! {
        Console { path, Outlet::<Route> {} }
    }
}

#[component]
fn CaptureWorkspace() -> Element {
    rsx! { bochi_ai_webui_view_observability::CaptureWorkspace { Outlet::<Route> {} } }
}

#[component]
fn FullRequests(query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_observability::FullRequests { route: format!("/requests/full?{query}") } }
}

#[component]
fn Conversation(id: String, query: RouteQuery) -> Element {
    rsx! { bochi_ai_webui_view_observability::Conversation { key: "{id}", id, query: query.to_string() } }
}

#[component]
fn RequestList(query: RouteQuery) -> Element {
    rsx! { Requests { page: Page::List } }
}

#[component]
fn List(resource: Resource, query: RouteQuery) -> Element {
    resource_page(resource, Page::List)
}
#[component]
fn Create(resource: Resource, query: RouteQuery) -> Element {
    resource_page(resource, Page::New)
}
#[component]
fn Detail(resource: Resource, id: String, query: RouteQuery) -> Element {
    resource_page(resource, Page::Detail(id))
}
#[component]
fn Edit(resource: Resource, id: String, query: RouteQuery) -> Element {
    resource_page(resource, Page::Edit(id))
}

/// Hands a resource path to the view that owns it. Read-only resources have no create or edit page.
fn resource_page(resource: Resource, page: Page) -> Element {
    if !resource.is_editable() && matches!(page, Page::New | Page::Edit(_)) {
        return rsx! { NotFound {} };
    }
    match resource {
        Resource::Keys => rsx! { Keys { page } },
        Resource::Teams => rsx! { Teams { page } },
        Resource::Users => rsx! { Users { page } },
        Resource::Budgets => rsx! { Budgets { page } },
        Resource::Models => rsx! { Models { page } },
        Resource::Providers => rsx! { Providers { page } },
        Resource::Subscriptions => rsx! { Subscriptions { page } },
        Resource::Pools => rsx! { Pools { page } },
        Resource::Policies => rsx! { Policies { page } },
        Resource::Requests => rsx! { Requests { page } },
        Resource::Quotas => rsx! { Quotas { page } },
    }
}

#[component]
fn Missing(segments: Vec<String>) -> Element {
    let _ = segments;
    rsx! { NotFound {} }
}

#[component]
fn NotFound() -> Element {
    rsx! {
        bochi_ai_webui_kit_core::PageHeader { title: "Page not found" }
        bochi_ai_webui_kit_core::EmptyState {
            title: "Nothing lives at this address",
            body: "The link may be old or mistyped.",
            action: rsx! { Link { class: "button", to: "/", "Go to the overview" } },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Route;
    use std::str::FromStr;

    #[test]
    fn oidc_and_settings_accept_query_strings() {
        assert!(matches!(
            Route::from_str("/oidc"),
            Ok(Route::OidcPage { .. })
        ));
        assert!(matches!(
            Route::from_str("/oidc?tab=preview&from=menu"),
            Ok(Route::OidcPage { .. })
        ));
        assert!(matches!(
            Route::from_str("/settings"),
            Ok(Route::SettingsPage { .. })
        ));
        assert!(matches!(
            Route::from_str("/settings?section=logging"),
            Ok(Route::SettingsPage { .. })
        ));
    }
}
