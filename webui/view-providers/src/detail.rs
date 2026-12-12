use super::command::{Command, ProviderCommand, Target, test_connection};
use super::labels::{access_label, auth_label, catalog_label, is_subscription};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge, Tabs,
    Tone, use_toaster,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value};
use dioxus::prelude::*;

const TABS: [&str; 2] = ["Overview", "Models"];

/// `/providers/:id`: status and actions, then Overview and Models tabs.
#[component]
pub(crate) fn ProviderDetail(id: String) -> Element {
    let toaster = use_toaster();
    let lookup = id.clone();
    let mut record = use_resource(move || {
        let id = lookup.clone();
        async move { providers::get(&id).await }
    });
    let key_id = id.clone();
    let mut key = use_resource(move || {
        let id = key_id.clone();
        async move { providers::credential_state(&id).await }
    });
    let catalog = use_resource(providers::catalog);
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut pending = use_signal(|| None::<Command>);
    let mut testing = use_signal(|| false);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Providers", Resource::Providers.list()),
            Crumb::here(label),
        ]
    };
    let read = record.read();
    let provider = match &*read {
        None => {
            return rsx! { PageHeader { title: "Provider", crumbs: crumbs("Loading") } div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } } };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Provider", crumbs: crumbs("Not found") }
                EmptyState { title: "Provider not found", body: "No provider has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Providers.list(), "Back to providers" } } }
            };
        }
        Some(Err(error)) => {
            return rsx! { PageHeader { title: "Provider", crumbs: crumbs("Error") } ErrorState { message: error.to_string(), onretry: move |_| record.restart() } };
        }
        Some(Ok(provider)) => provider.clone(),
    };
    let p = &provider.data;
    let name = p.name.clone().unwrap_or_else(|| id.clone());
    let tiles = catalog
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let access = access_label(p.kind, p.auth);
    let wants_key = access == "API key";
    let key_state = key
        .read()
        .as_ref()
        .map(|r| r.as_ref().map(|state| state.configured).map_err(|_| ()));
    let target = Target {
        id: id.clone(),
        name: name.clone(),
        version: provider.version,
    };
    let test = {
        let (id, name) = (id.clone(), name.clone());
        move |_| {
            let (id, name) = (id.clone(), name.clone());
            async move {
                testing.set(true);
                test_connection(id, name, toaster).await;
                testing.set(false);
            }
        }
    };
    let mut secondary = vec![MenuItem::new(
        if testing() {
            "Testing…"
        } else {
            "Test connection"
        },
        IconName::Play,
        move |_| {
            if !testing() {
                spawn(test(()));
            }
        },
    )];
    if wants_key {
        secondary.push(MenuItem::new("Set API key", IconName::Key, move |_| {
            pending.set(Some(Command::SetKey))
        }));
    }
    rsx! {
        PageHeader {
            title: name.clone(),
            crumbs: crumbs(&name),
            aside: rsx! { StatusBadge { tone: if p.enabled { Tone::Good } else { Tone::Neutral }, label: if p.enabled { "Enabled" } else { "Disabled" } } },
            actions: rsx! {
                HeaderActions {
                    secondary,
                    primary: rsx! { Link { class: "button primary", to: Resource::Providers.edit(&id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![MenuItem::new("Delete", IconName::Trash, move |_| pending.set(Some(Command::Delete))).danger()],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Provider ID" } dd { Id { value: id.clone(), head: 24 } } }
            div { dt { "Type" } dd { "{catalog_label(p, &tiles)}" } }
            div { dt { "Billing" } dd { if p.metered { "Metered" } else { "Flat" } } }
            div { dt { "Credential" } dd {
                match (wants_key, key_state) {
                    (false, _) => rsx! { "{access}" },
                    (true, None) => rsx! { Skeleton { width: "60%" } },
                    (true, Some(Ok(true))) => rsx! { StatusBadge { tone: Tone::Good, label: "Key stored" } },
                    (true, Some(Ok(false))) => rsx! { StatusBadge { tone: Tone::Bad, label: "No key yet" } },
                    (true, Some(Err(()))) => rsx! {
                        span { class: "field-error", "Could not check" }
                        " "
                        button { class: "button small", r#type: "button", onclick: move |_| key.restart(), "Retry" }
                    },
                }
            } }
        }
        Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |index| tab_param.set(tab_value(&TABS, index)) }
        div { role: "tabpanel",
            if tab() == 0 {
                dl { class: "settings-list",
                    div { dt { "Endpoint" } dd {
                        match &p.base_url {
                            Some(url) => rsx! { code { "{url}" } },
                            None => rsx! { span { class: "muted", "The vendor's fixed endpoint" } },
                        }
                    } }
                    if !is_subscription(p.kind) { div { dt { "Authentication" } dd { "{auth_label(p.auth)}" } } }
                    if is_subscription(p.kind) {
                        div { dt { "Accounts" } dd { Link { to: Resource::Subscriptions.list(), "Manage on Subscriptions" } } }
                        div { dt { "Sign-in client" } dd { "{p.oauth_client_id.as_deref().unwrap_or(\"The vendor CLI's client\")}" } }
                    }
                }
            } else {
                super::models::ProviderModels { id: id.clone(), subscription: is_subscription(p.kind) }
            }
        }
        if let Some(command) = pending() {
            ProviderCommand {
                target,
                command,
                onclose: move |_| pending.set(None),
                ondone: move |_| {
                    if command == Command::Delete { navigator().push(Resource::Providers.list()); } else { key.restart(); }
                },
            }
        }
    }
}
