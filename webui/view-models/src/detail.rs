use super::command::{Command, ModelCommand, Target as CommandTarget};
use super::units::{long_context, per_million, tokens};
use super::{
    lookups::{self, Destination},
    presets::capability_label,
    target::{Target, TargetKind},
    test::TestDrawer,
};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::models;
use bochi_ai_webui_day_usage::{DayUsage, UsageScope};
use bochi_ai_webui_format::money;
use bochi_ai_webui_kit_core::{
    Chips, Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem};
use bochi_ai_webui_paths::{Resource, with_query};
use dioxus::prelude::*;

/// `/models/:id`: one model's route and health, limits, prices, capabilities and last day of
/// traffic. Edit and the playground lead; test and lifecycle actions sit in the menu.
#[component]
pub(crate) fn ModelDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut record = use_resource(move || {
        let id = lookup.clone();
        async move { models::get(&id).await }
    });
    let names = use_resource(lookups::destinations);
    let mut pending = use_signal(|| None::<Command>);
    let mut testing = use_signal(|| false);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Models", Resource::Models.list()),
            Crumb::here(label),
        ]
    };
    let read = record.read();
    let model = match &*read {
        None => {
            return rsx! {
                PageHeader { title: "Model", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Model", crumbs: crumbs("Not found") }
                EmptyState { title: "Model not found", body: "No model is called {id}. It may have been deleted.",
                    action: rsx! { Link { class: "button", to: Resource::Models.list(), "Back to models" } } }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "Model", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| record.restart() }
            };
        }
        Some(Ok(model)) => model.clone(),
    };
    let data = model.data.clone();
    let target = Target::parse(&data.target);
    let names = names
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let covered = target.as_ref().is_some_and(Target::is_covered);
    let command_target = CommandTarget {
        id: model.id.clone(),
        version: model.version,
        model: data.clone(),
    };
    let toggle = if data.enabled {
        (Command::Disable, "Pause", IconName::Pause)
    } else {
        (Command::Enable, "Resume", IconName::Play)
    };
    let health = names.health(
        target.as_ref(),
        data.enabled,
        crate::lookups::is_priced(&data),
    );
    let (tone, status) = health.badge();
    let pool = target
        .as_ref()
        .filter(|t| t.is_covered())
        .and_then(|t| names.find(t))
        .cloned();
    let capture_path = with_query("/requests/full", &[("model", &model.id)]);
    let mut secondary = Vec::new();
    if data.enabled {
        let to = with_query("/playground", &[("model", model.id.as_str())]);
        secondary.push(MenuItem::new(
            "Open in playground",
            IconName::External,
            move |_| {
                navigator().push(to.clone());
            },
        ));
    }
    rsx! {
        PageHeader {
            title: model.id.clone(),
            crumbs: crumbs(&model.id),
            aside: rsx! { StatusBadge { tone, label: status } },
            actions: rsx! {
                HeaderActions {
                    secondary,
                    primary: rsx! { Link { class: "button primary", to: Resource::Models.edit(&model.id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![
                        MenuItem::new("Full request logs", IconName::Search, move |_| { navigator().push(capture_path.clone()); }),
                        MenuItem::new("Send a test request", IconName::Play, move |_| testing.set(true)),
                        MenuItem::new(toggle.1, toggle.2, move |_| pending.set(Some(toggle.0))),
                        MenuItem::new("Delete", IconName::Trash, move |_| pending.set(Some(Command::Delete))).danger(),
                    ],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Route" } dd {
                match &target {
                    Some(t) => {
                        let (kind, to) = match t.kind() {
                            TargetKind::Provider => ("Provider", Resource::Providers.detail(t.id())),
                            TargetKind::Pool => ("Pool", Resource::Pools.detail(t.id())),
                        };
                        rsx! { Link { to, "{names.name(t)}" } span { class: "muted", " · {kind}" } }
                    }
                    None => rsx! { "{data.target}" },
                }
            } }
            div { dt { "Health" } dd { {route_health(pool.as_ref())} } }
            div { dt { "Upstream model" } dd { Id { value: data.upstream_model.clone(), head: 28, tail: 6 } } }
            div { dt { "Timeout" } dd { "{data.timeout_seconds} s" } }
        }
        div { class: "panel-grid model-panels",
            section { class: "panel",
                h2 { "Limits" }
                dl { class: "settings-list compact",
                    div { dt { "Context window" } dd { "{tokens(data.max_input_tokens)} tokens" } }
                    div { dt { "Max output" } dd { "{tokens(data.max_output_tokens)} tokens" } }
                }
            }
            section { class: "panel",
                h2 { "Pricing per 1M tokens" }
                if covered {
                    p { class: "muted", "Covered by the plan. These apply only when the pool's fallback serves." }
                }
                dl { class: "settings-list compact",
                    div { dt { "Input" } dd { "{per_million(data.input_micros_per_million)}" } }
                    div { dt { "Output" } dd { "{per_million(data.output_micros_per_million)}" } }
                    div { dt { "Cached input" } dd { {data.cached_input_micros_per_million.map_or_else(|| "Billed as input".into(), per_million)} } }
                    div { dt { "Long prompts" } dd { {data.long_context.as_ref().map_or_else(|| "Same rates".into(), long_context)} } }
                    if data.request_micros > 0 {
                        div { dt { "Request fee" } dd { "{money(data.request_micros)}" } }
                    }
                }
            }
            section { class: "panel",
                h2 { "Capabilities" }
                if data.capabilities.is_empty() {
                    p { class: "muted", "Text only" }
                } else {
                    Chips { items: data.capabilities.iter().map(|c| capability_label(*c).to_string()).collect::<Vec<_>>() }
                }
                h2 { "Access" }
                match &data.resource_team {
                    Some(team) => rsx! { p { "Dedicated to " Link { to: Resource::Teams.detail(team), "{team}" } } },
                    None => rsx! { p { class: "muted", "Any team that grants it" } },
                }
            }
        }
        section { class: "panel usage-section",
            h2 { "Last 24 hours" }
            DayUsage { scope: UsageScope::Model(model.id.clone()) }
        }
        if let Some(command) = pending() {
            ModelCommand {
                target: command_target,
                command,
                onclose: move |_| pending.set(None),
                ondone: move |_| {
                    if command == Command::Delete {
                        navigator().push(Resource::Models.list());
                    } else {
                        record.restart();
                    }
                },
            }
        }
        if testing() {
            TestDrawer { model: model.id.clone(), onclose: move |_| testing.set(false) }
        }
    }
}

// What the route can do now: ready accounts and the fallback for a pool, direct for a provider.
fn route_health(pool: Option<&Destination>) -> Element {
    let Some(pool) = pool else {
        return rsx! { span { class: "muted", "Direct to the provider" } };
    };
    let accounts = match pool.ready {
        Some(n) => format!("{n} of {} accounts ready", pool.members),
        None => bochi_ai_webui_format::count(pool.members as i64, "account", "accounts"),
    };
    rsx! {
        "{accounts}"
        if let Some(fallback) = &pool.fallback {
            span { class: "muted", " · falls back to " Link { to: Resource::Providers.detail(fallback), "{fallback}" } }
        }
    }
}
