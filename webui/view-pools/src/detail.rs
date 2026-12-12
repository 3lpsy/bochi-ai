use super::delete::{DeletePool, Target};
use super::labels::{plan_label, stale_label, strategy_label};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, Tabs,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value, with_query};
use dioxus::prelude::*;

const TABS: [&str; 3] = ["Members", "Routing preview", "Settings"];

/// `/pools/:id`: the pool's route and balancing, then Members and Routing preview tabs.
#[component]
pub(crate) fn PoolDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut record = use_resource(move || {
        let id = lookup.clone();
        async move { pools::get(&id).await }
    });
    let providers = use_resource(super::lookups::providers);
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut deleting = use_signal(|| false);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Pools", Resource::Pools.list()),
            Crumb::here(label),
        ]
    };
    let read = record.read();
    let pool = match &*read {
        None => {
            return rsx! { PageHeader { title: "Pool", crumbs: crumbs("Loading") } div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } } };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Pool", crumbs: crumbs("Not found") }
                EmptyState { title: "Pool not found", body: "No pool has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Pools.list(), "Back to pools" } } }
            };
        }
        Some(Err(error)) => {
            return rsx! { PageHeader { title: "Pool", crumbs: crumbs("Error") } ErrorState { message: error.to_string(), onretry: move |_| record.restart() } };
        }
        Some(Ok(pool)) => pool.clone(),
    };
    let data = &pool.data;
    let name = data.name.clone().unwrap_or_else(|| id.clone());
    let known = providers
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let provider_name = |pid: &str| {
        known
            .get(pid)
            .map_or_else(|| pid.to_owned(), |p| p.name.clone())
    };
    let minutes = data.max_age_seconds.div_ceil(60);
    let add_models = with_query(&Resource::Subscriptions.create(), &[("pool", id.as_str())]);
    rsx! {
        PageHeader {
            title: name.clone(),
            crumbs: crumbs(&name),
            subtitle: "Models target this pool as pool:{id}.",
            actions: rsx! {
                // "Add models" opens the connect wizard's model step for this pool; phones fold it into the menu.
                HeaderActions {
                    secondary: vec![MenuItem::new("Add models", IconName::Plus, move |_| { navigator().push(add_models.clone()); })],
                    primary: rsx! { Link { class: "button primary", to: Resource::Pools.edit(&id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![MenuItem::new("Delete", IconName::Trash, move |_| deleting.set(true)).danger()],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Pool ID" } dd { Id { value: id.clone(), head: 24 } } }
            div { dt { "Provider" } dd { Link { to: Resource::Providers.detail(&data.provider), "{provider_name(&data.provider)}" } } }
            div { dt { "Plan" } dd { "{plan_label(data.plan.name())}" } }
            div { dt { "Balancing" } dd { "{strategy_label(data.strategy)}" } }
        }
        Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |index| tab_param.set(tab_value(&TABS, index)) }
        div { role: "tabpanel",
            match tab() {
                0 => rsx! { super::roster::Roster { members: data.members.clone(), weighted: strategy_label(data.strategy) == "Weighted rotation" } },
                1 => rsx! { super::preview::Preview { id: id.clone() } },
                _ => rsx! {
                    dl { class: "settings-list",
                        div { dt { "Reserve" } dd { "{data.reserve_percent}% of quota kept back" } }
                        div { dt { "Quota freshness" } dd { {bochi_ai_webui_format::count(minutes as i64, "minute", "minutes")} } }
                        div { dt { "Unknown quota" } dd { "{stale_label(data.stale)}" } }
                        div { dt { "Session affinity" } dd { if data.affinity { "On" } else { "Off" } } }
                        div { dt { "Fallback" } dd {
                            match &data.fallback {
                                Some(f) => rsx! { Link { to: Resource::Providers.detail(f), "{provider_name(f)}" } },
                                None => rsx! { span { class: "muted", "None. Requests are refused when every account is spent." } },
                            }
                        } }
                    }
                },
            }
        }
        if deleting() {
            DeletePool {
                target: Target { id: id.clone(), name: name.clone(), version: pool.version },
                onclose: move |_| deleting.set(false),
                ondone: move |_| { navigator().push(Resource::Pools.list()); },
            }
        }
    }
}
