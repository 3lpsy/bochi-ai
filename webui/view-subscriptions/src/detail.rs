use super::account::{Account, account};
use super::command::{AccountCommand, Command};
use super::state::{Credential, credential, routing};
use super::{import::Import, reauth::ReAuth};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge, Tabs,
    Time, now,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value};
use bochi_ai_webui_view_quotas::{WindowBars, windows};
use chrono::DateTime;
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Run(Command),
    ReAuth,
    Import,
}

const TABS: [&str; 4] = ["Quota", "Usage", "Pools", "Credential"];

/// `/subscriptions/:id`: credential and routing state, quota bars and every action.
#[component]
pub(crate) fn AccountDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut loaded = use_resource(move || account(lookup.clone()));
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut open = use_signal(|| None::<Open>);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Subscriptions", Resource::Subscriptions.list()),
            Crumb::here(label),
        ]
    };
    let read = loaded.read();
    let current: Account = match &*read {
        None => {
            return rsx! {
                PageHeader { title: "Subscription", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Subscription", crumbs: crumbs("Not found") }
                EmptyState { title: "Subscription not found", body: "No account has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Subscriptions.list(), "Back to subscriptions" } } }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "Subscription", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| loaded.restart() }
            };
        }
        Some(Ok(found)) => found.clone(),
    };
    let at = now();
    let credential = credential(&current);
    let routing = routing(&current, at.timestamp());
    let status = current.status.clone();
    let health = status.as_ref().and_then(|s| s.health.clone());
    let stamp = |value: Option<i64>| value.and_then(|v| DateTime::from_timestamp(v, 0));
    let quota = status
        .as_ref()
        .map(|s| s.windows.clone())
        .unwrap_or_default();
    let cooling = health
        .as_ref()
        .map(|h| h.cooldown_until)
        .filter(|until| *until > at.timestamp());
    let toggle = if current.enabled {
        (Command::Pause, "Pause", IconName::Pause)
    } else {
        (Command::Resume, "Resume", IconName::Play)
    };
    let mut run = move |what: Open| open.set(Some(what));
    rsx! {
        PageHeader {
            title: current.name.clone(),
            crumbs: crumbs(&current.name),
            subtitle: format!("{} · {}", current.provider, current.plan_label()),
            aside: rsx! {
                // A working credential goes without saying; the routing badge carries the state.
                if credential != Credential::Connected {
                    StatusBadge { tone: credential.tone(), label: credential.label(at) }
                }
                StatusBadge { tone: routing.tone(), label: routing.label() }
            },
            actions: rsx! {
                HeaderActions {
                    secondary: vec![
                        MenuItem::new("Sign in again", IconName::Rotate, move |_| run(Open::ReAuth)),
                        MenuItem::new(toggle.1, toggle.2, move |_| run(Open::Run(toggle.0))),
                    ],
                    primary: rsx! { Link { class: "button primary", to: Resource::Subscriptions.edit(&current.id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![MenuItem::new("Delete", IconName::Trash, move |_| run(Open::Run(Command::Delete))).danger()],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Account ID" } dd { Id { value: current.id.clone(), head: 14 } } }
            div { dt { "Email" } dd { span { class: "truncate", title: current.email.clone().unwrap_or_default(), "{bochi_ai_webui_format::or_empty(current.email.as_deref())}" } } }
            div { dt { "Provider" } dd { Link { to: Resource::Providers.detail(&current.provider_id), "{current.provider}" } } }
            div { dt { "Credential expires" } dd { Time { at: stamp(health.as_ref().and_then(|h| h.expires_at)), never: "Unknown" } } }
            div { dt { "Quota checked" } dd { Time { at: stamp(health.as_ref().and_then(|h| h.checked_at)), never: "Never" } } }
        }
        if let Some(message) = status.as_ref().and_then(|s| s.last_error.clone()) {
            div { class: "note warn", Icon { name: IconName::Alert } span { "Last error: {message}" } }
        }
        if let Some(until) = cooling {
            div { class: "note warn", Icon { name: IconName::Pause } span { "Cooling down after an upstream limit. Routing resumes " Time { at: stamp(Some(until)) } "." } }
        }
        if current.is_setup_unfinished() {
            div { class: "note warn", role: "status", Icon { name: IconName::Info }
                span { "In no pool yet, so no model can use this account." }
                Link { class: "button small primary", to: crate::wizard::finish_setup(&current.id), "Finish setup" }
            }
        }
        Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |index| tab_param.set(tab_value(&TABS, index)) }
        div { role: "tabpanel",
            match tab() {
                0 => rsx! {
                    div { class: "quota-panel",
                        WindowBars { windows: windows(&quota) }
                        if current.is_quota_checkable() {
                            button { class: "button", r#type: "button", onclick: move |_| run(Open::Run(Command::CheckQuota)), Icon { name: IconName::Rotate } "Check quota now" }
                        }
                    }
                },
                1 => rsx! { bochi_ai_webui_day_usage::DayUsage { scope: bochi_ai_webui_day_usage::UsageScope::Account(current.id.clone()) } },
                2 => rsx! { super::memberships::AccountPools { account: current.id.clone() } },
                _ => rsx! {
                    div { class: "credential-panel",
                        p {
                            if current.can_import_credential {
                                "Bochi refreshes the credential before it expires. Sign in again if the provider revoked it, or import a CLI's credential file."
                            } else {
                                "Bochi refreshes the credential before it expires. Sign in again if the provider revoked it."
                            }
                        }
                        div { class: "page-actions",
                            button { class: "button", r#type: "button", onclick: move |_| run(Open::Run(Command::Refresh)), "Refresh now" }
                            if current.can_import_credential {
                                button { class: "button", r#type: "button", onclick: move |_| run(Open::Import), "Import credential file" }
                            }
                        }
                    }
                },
            }
        }
        match open() {
            Some(Open::ReAuth) => rsx! { ReAuth { account: current.clone(), onclose: move |_| open.set(None), ondone: move |_| loaded.restart() } },
            Some(Open::Import) => rsx! { Import { account: current.clone(), onclose: move |_| open.set(None), ondone: move |_| loaded.restart() } },
            Some(Open::Run(command)) => rsx! {
                AccountCommand { account: current.clone(), command, onclose: move |_| open.set(None),
                    ondone: move |_| if command == Command::Delete { navigator().push(Resource::Subscriptions.list()); } else { loaded.restart() },
                }
            },
            None => rsx! {},
        }
    }
}
