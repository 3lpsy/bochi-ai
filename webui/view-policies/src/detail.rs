use super::columns::{limit, switch};
use super::delete::{DeletePolicy, Target};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::policies;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton,
};
use bochi_ai_webui_kit_table::{MenuItem, OverflowMenu};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/policies/:id`: the team's limits and switches, with Edit and Delete.
#[component]
pub(crate) fn PolicyDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut policy = use_resource(move || {
        let id = lookup.clone();
        async move { policies::get_one(&id).await }
    });
    let teams = use_resource(super::lookups::team_names);
    let mut pending = use_signal(|| None::<Target>);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Policies", Resource::Policies.list()),
            Crumb::here(label),
        ]
    };
    let read = policy.read();
    let record = match &*read {
        None => {
            return rsx! {
                PageHeader { title: "Policy", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Policy", crumbs: crumbs("Not found") }
                EmptyState {
                    title: "Policy not found",
                    body: "The team {id} has no policy, so it uses the gateway defaults.",
                    action: rsx! { Link { class: "button", to: Resource::Policies.create(), "Create policy" } },
                }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "Policy", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| policy.restart() }
            };
        }
        Some(Ok(record)) => record.clone(),
    };
    let team = teams
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .and_then(|names| names.get(&record.id).cloned())
        .unwrap_or_else(|| record.id.clone());
    let limits = &record.data;
    let target = Target {
        id: record.id.clone(),
        team: team.clone(),
        version: record.version,
    };
    rsx! {
        PageHeader {
            title: "{team}",
            crumbs: crumbs(&team),
            subtitle: "Applies to every key of this team.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Policies.edit(&record.id),
                    Icon { name: IconName::Pencil } "Edit"
                }
                OverflowMenu { label: "More actions", bordered: true, items: vec![
                    MenuItem::new("Delete", IconName::Trash, move |_| pending.set(Some(target.clone()))).danger(),
                ] }
            },
        }
        dl { class: "facts-row",
            div { dt { "Team" } dd { Link { to: Resource::Teams.detail(&record.id), "{team}" } } }
            div { dt { "Team ID" } dd { Id { value: record.id.clone(), head: 12 } } }
            div { dt { "Revision" } dd { "{record.version}" } }
        }
        h2 { class: "section-title", "Limits" }
        dl { class: "settings-list",
            div { dt { "Requests per minute" } dd { {limit(limits.rpm)} } }
            div { dt { "Tokens per minute" } dd { {limit(limits.tpm)} } }
            div { dt { "Concurrent requests" } dd { {limit(limits.concurrency)} } }
            div { dt { "Retries before first byte" } dd { "{limits.retries}" } }
        }
        h2 { class: "section-title", "Switches" }
        dl { class: "settings-list",
            div { dt { "Hosted fallback for local requests" } dd { {switch(limits.allow_hosted)} } }
            div { dt { "Reject credential-bearing inputs" } dd { {switch(limits.guard_credentials)} } }
        }
        if let Some(target) = pending() {
            DeletePolicy {
                target,
                onclose: move |_| pending.set(None),
                ondone: move |_| { navigator().push(Resource::Policies.list()); },
            }
        }
    }
}
