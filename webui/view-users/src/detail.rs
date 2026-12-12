use super::person::{Person, role_label, status, team_names};
use super::toggle::{Target, Toggle};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::users;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem};
use bochi_ai_webui_paths::Resource;
use bochi_ai_webui_view_keys::{KeyScope, KeyTable};
use dioxus::prelude::*;

/// `/users/:id`: who they are, their role, team and month's spend, then the keys they own.
#[component]
pub(crate) fn UserDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut user = use_resource(move || {
        let id = lookup.clone();
        async move { users::get_one(&id).await }
    });
    let teams = use_resource(team_names);
    let mut pending = use_signal(|| None::<Target>);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Users", Resource::Users.list()),
            Crumb::here(label),
        ]
    };
    let names = teams
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let person = match &*user.read() {
        None => {
            return rsx! {
                PageHeader { title: "User", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..5 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "User", crumbs: crumbs("Not found") }
                EmptyState {
                    title: "User not found",
                    body: "No user has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Users.list(), "Back to users" } },
                }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "User", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| user.restart() }
            };
        }
        Some(Ok(record)) => Person::new(record.clone(), &names),
    };
    let capture_path = bochi_ai_webui_paths::with_query("/requests/full", &[("user", &person.id)]);
    let (tone, label) = status(person.disabled);
    let target = Target {
        id: person.id.clone(),
        name: person.name.clone(),
        version: person.version,
        disabled: person.disabled,
    };
    rsx! {
        PageHeader {
            title: person.name.clone(),
            crumbs: crumbs(&person.name),
            aside: rsx! { StatusBadge { tone, label } },
            actions: rsx! {
                HeaderActions {
                    menu: vec![MenuItem::new("Full request logs", IconName::Search, move |_| { navigator().push(capture_path.clone()); })],
                    secondary: vec![if person.disabled {
                        MenuItem::new("Enable", IconName::Play, move |_| pending.set(Some(target.clone())))
                    } else {
                        MenuItem::new("Disable", IconName::Pause, move |_| pending.set(Some(target.clone())))
                    }],
                    primary: rsx! { Link { class: "button primary", to: Resource::Users.edit(&person.id), Icon { name: IconName::Pencil } "Edit" } },
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "User ID" } dd { Id { value: person.id.clone(), head: 16 } } }
            div { dt { "Email" } dd { {person.email.clone().unwrap_or_else(|| bochi_ai_webui_format::EMPTY.into())} } }
            div { dt { "Role" } dd { span { class: "chip", {role_label(&person.role)} } } }
            div { dt { "Team" } dd {
                match person.team.clone() {
                    Some((team_id, name)) => rsx! { Link { class: "chip", to: Resource::Teams.detail(&team_id), "{name}" } },
                    None => rsx! { span { class: "muted", "No team" } },
                }
            } }
            super::spend::SpendFact { user_id: person.id.clone() }
        }
        h2 { class: "section-title", "Keys they own" }
        KeyTable { scope: KeyScope { user_id: Some(person.id.clone()), ..Default::default() } }
        if let Some(target) = pending() {
            Toggle { target, onclose: move |_| pending.set(None), ondone: move |_| user.restart() }
        }
    }
}
