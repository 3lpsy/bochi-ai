use super::person::{Person, role_label, status, team_names};
use super::toggle::{Target, Toggle};
use bochi_ai_webui_client_records::users;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, Id, PageHeader, StatusBadge, Time};
use bochi_ai_webui_kit_table::{
    Column, DataTable, FilterBar, FilterSelect, MenuItem, Pager, RowActions, SearchInput,
    use_query_state, use_search,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::DirectoryPageParams;
use dioxus::prelude::*;

const PAGE_SIZE: usize = 50;

/// `/users`: everyone who can sign in, with role, team and status.
#[component]
pub(crate) fn UserList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut page = use_query_state("page", 1_usize);
    let mut team = use_query_state("team", String::new());
    let mut state = use_query_state("status", String::new());
    let mut pending = use_signal(|| None::<Target>);
    let applied = use_search(search, page);
    let mut list = use_resource(move || {
        let params = DirectoryPageParams {
            page: page(),
            page_size: PAGE_SIZE,
            search: applied(),
            active: match state().as_str() {
                "active" => Some(true),
                "disabled" => Some(false),
                _ => None,
            },
            team_id: Some(team()).filter(|t| !t.is_empty()),
            ..Default::default()
        };
        async move { users::list(&params).await }
    });
    let teams = use_resource(team_names);
    let names = teams
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let (total, error, rows) = match &*list.read() {
        None => (0, None, None),
        Some(Err(e)) => (0, Some(e.to_string()), None),
        Some(Ok(found)) => (
            found.total,
            None,
            Some(
                found
                    .items
                    .iter()
                    .cloned()
                    .map(|r| Person::new(r, &names))
                    .collect::<Vec<_>>(),
            ),
        ),
    };
    let count = rows.as_ref().map(|_| match total {
        1 => "1 user".to_string(),
        n => format!("{n} users"),
    });
    let filtered = !search.read().is_empty() || !team.read().is_empty() || !state.read().is_empty();
    let empty = if filtered {
        rsx! { EmptyState { title: "No matching users", body: "Change the search or filters.", icon: IconName::Search } }
    } else {
        rsx! { EmptyState {
            title: "No users yet",
            body: "People appear here the first time they sign in. Add one to set their role in advance.",
            action: rsx! { Link { class: "button primary", to: Resource::Users.create(), "Create user" } },
        } }
    };
    rsx! {
        PageHeader {
            title: "Users",
            subtitle: "People who sign in to the console. Sign-in creates them; add one here to grant a role first.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Users.create(), Icon { name: IconName::Plus } "Create user" }
            },
        }
        FilterBar { count,
            SearchInput { label: "Search names, emails or IDs", value: search(), oninput: move |t| search.set(t) }
            FilterSelect { label: "Team", all: "All teams", value: team(),
                options: names.iter().map(|(id, n)| (id.clone(), n.clone())).collect::<Vec<_>>(),
                onchange: move |v| { team.set(v); page.set(1); } }
            FilterSelect { label: "Status", all: "All statuses", value: state(),
                options: vec![("active".into(), "Active".into()), ("disabled".into(), "Disabled".into())],
                onchange: move |v| { state.set(v); page.set(1); } }
        }
        DataTable {
            error,
            onretry: move |_| list.restart(),
            label: "Users",
            columns: columns(),
            rows,
            onopen: move |row: Person| { navigator().push(Resource::Users.detail(&row.id)); },
            actions: move |row: Person| row_actions(row, pending),
            empty,
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
        if let Some(target) = pending() {
            Toggle { target, onclose: move |_| pending.set(None), ondone: move |_| list.restart() }
        }
    }
}

fn columns() -> Vec<Column<Person>> {
    vec![
        Column::new("user", "User", |p: &Person| {
            rsx! {
                div { class: "cell-stack",
                    Link { class: "row-title", to: Resource::Users.detail(&p.id), "{p.name}" }
                    match &p.email {
                        Some(email) => rsx! { span { class: "muted", "{email}" } },
                        None => rsx! { Id { value: p.id.clone() } },
                    }
                }
            }
        }),
        Column::new(
            "role",
            "Role",
            |p: &Person| rsx! { span { class: "chip", {role_label(&p.role)} } },
        ),
        Column::new("team", "Team", |p: &Person| match &p.team {
            Some((_, name)) => rsx! { "{name}" },
            None => rsx! { span { class: "muted", "No team" } },
        }),
        Column::new("status", "Status", |p: &Person| {
            let (tone, label) = status(p.disabled);
            rsx! { StatusBadge { tone, label } }
        }),
        Column::new(
            "signed_in",
            "Last sign-in",
            |p: &Person| rsx! { Time { at: p.last_sign_in_at, never: "Never" } },
        )
        .low(),
    ]
}

fn row_actions(row: Person, mut pending: Signal<Option<Target>>) -> Element {
    let target = Target {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version,
        disabled: row.disabled,
    };
    let (label, icon, danger) = if row.disabled {
        ("Enable", IconName::Play, false)
    } else {
        ("Disable", IconName::Pause, false)
    };
    rsx! {
        RowActions {
            name: row.name.clone(),
            edit: Resource::Users.edit(&row.id),
            menu: vec![MenuItem {
                label: label.into(),
                icon,
                danger,
                onselect: Callback::new(move |_| pending.set(Some(target.clone()))),
            }],
        }
    }
}
