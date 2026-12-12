use super::command::{Command, KeyCommand, Target};
use super::overview::KeyFacts;
use super::{row::model_labels, status::StatusView};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::keys;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge, Tabs,
    Time,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value};
use bochi_ai_wire_keys::KeyStatus;
use dioxus::prelude::*;

const TABS: [&str; 2] = ["Overview", "Settings"];

/// `/keys/:id`: the key's status and actions, then Overview (limits, spend, requests) and Settings.
#[component]
pub(crate) fn KeyDetail(id: String) -> Element {
    let mut playground = use_context::<bochi_ai_webui_provider_playground::PlaygroundSession>();
    let lookup = id.clone();
    let mut info = use_resource(move || {
        let id = lookup.clone();
        async move { keys::info(&id).await }
    });
    let teams = use_resource(super::lookups::team_names);
    let budgets = use_resource(super::lookups::budget_facts);
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut pending = use_signal(|| None::<(Target, Command)>);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Virtual keys", Resource::Keys.list()),
            Crumb::here(label),
        ]
    };
    let read = info.read();
    let body = match &*read {
        None => rsx! {
            PageHeader { title: "Virtual key", crumbs: crumbs("Loading") }
            div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
        },
        Some(Err(ApiError::Rejected(404, _))) => rsx! {
            PageHeader { title: "Virtual key", crumbs: crumbs("Not found") }
            EmptyState {
                title: "Key not found",
                body: "No virtual key has the ID {id}. It may have been typed wrong.",
                action: rsx! { Link { class: "button", to: Resource::Keys.list(), "Back to virtual keys" } },
            }
        },
        Some(Err(error)) => rsx! {
            PageHeader { title: "Virtual key", crumbs: crumbs("Error") }
            ErrorState { message: error.to_string(), onretry: move |_| info.restart() }
        },
        Some(Ok(key)) => {
            let state = key.data.status;
            let data = &key.data;
            let team = teams
                .read()
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .and_then(|names| names.get(&data.team_id).cloned())
                .unwrap_or_else(|| data.team_id.clone());
            let budget = data.budget_id.as_ref().map(|id| {
                budgets
                    .read()
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .and_then(|all| all.get(id).cloned())
                    .unwrap_or_else(|| super::lookups::BudgetFacts {
                        id: id.clone(),
                        name: id.clone(),
                        cap: None,
                    })
            });
            let facts = KeyFacts {
                id: data.key_id.clone(),
                spend: key.spend_micros,
                limit: data.max_budget_micros,
                budget: budget.clone(),
                models: model_labels(&data.models),
                fingerprint: key.credential_fingerprint.clone(),
                secret_hint: data.secret_hint.clone(),
                can_rotate: !state.is_final(),
            };
            let target = Target {
                id: data.key_id.clone(),
                alias: data.key_alias.clone(),
                version: key.version,
            };
            let toggle = if state == KeyStatus::Disabled {
                (Command::Enable, "Enable", IconName::Play)
            } else {
                (Command::Disable, "Disable", IconName::Pause)
            };
            let toggle_target = target.clone();
            let mut secondary = vec![MenuItem::new(toggle.1, toggle.2, move |_| {
                pending.set(Some((toggle_target.clone(), toggle.0)))
            })];
            if state == KeyStatus::Active {
                let key_id = data.key_id.clone();
                secondary.push(MenuItem::new(
                    "Open in playground",
                    IconName::Play,
                    move |_| {
                        playground.conversation.write().select_key(key_id.clone());
                        navigator().push("/playground");
                    },
                ));
            }
            let revoke_target = target.clone();
            let rotate_target = target;
            rsx! {
                PageHeader {
                    title: data.key_alias.clone(),
                    crumbs: crumbs(&data.key_alias),
                    aside: rsx! { StatusBadge { tone: state.tone(), label: state.label() } },
                    actions: if state.is_final() { None } else {
                        Some(rsx! {
                            HeaderActions {
                                secondary: secondary.clone(),
                                primary: rsx! { Link { class: "button primary", to: Resource::Keys.edit(&data.key_id), Icon { name: IconName::Pencil } "Edit" } },
                                menu: vec![MenuItem::new("Revoke", IconName::Trash, move |_| pending.set(Some((revoke_target.clone(), Command::Revoke)))).danger()],
                            }
                        })
                    },
                }
                dl { class: "facts-row",
                    div { dt { "Key ID" } dd { Id { value: data.key_id.clone(), head: 12 } } }
                    div { dt { "Team" } dd { Link { to: Resource::Teams.detail(&data.team_id), "{team}" } } }
                    div { dt { "Created" } dd { Time { at: data.created_at } } }
                    div { dt { "Expires" } dd { Time { at: data.expires_at, never: "Never" } } }
                }
                Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |index| tab_param.set(tab_value(&TABS, index)) }
                div { role: "tabpanel",
                    if tab() == 0 {
                        super::overview::Overview { facts, onrotate: move |_| pending.set(Some((rotate_target.clone(), Command::Rotate))) }
                    } else {
                        super::settings::Settings { settings: super::settings::KeySettings::new(data, team.clone(), budget.map(|b| (b.id, b.name))) }
                    }
                }
            }
        }
    };
    // Rendered outside the resource match so a transient reload error cannot unmount a secret modal.
    rsx! {
        {body}
        if let Some((target, command)) = pending() {
            KeyCommand {
                target,
                command,
                onclose: move |_| pending.set(None),
                ondone: move |_| info.restart(),
            }
        }
    }
}
