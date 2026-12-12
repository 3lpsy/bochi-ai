use super::archive::{Archive, Target};
use super::columns::{TeamRow, columns};
use bochi_ai_webui_client_records::teams;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, PageHeader};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, FilterSelect, MenuItem, Pager, RowActions, SearchInput, use_query_state,
    use_search,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::DirectoryPageParams;
use dioxus::prelude::*;

const PAGE_SIZE: usize = 50;

/// `/teams`: every team with its members, grants, spend and status.
#[component]
pub(crate) fn TeamList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut page = use_query_state("page", 1_usize);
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
                "archived" => Some(false),
                _ => None,
            },
            ..Default::default()
        };
        async move { teams::list(&params).await }
    });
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
                    .map(TeamRow::from)
                    .collect::<Vec<_>>(),
            ),
        ),
    };
    let count = rows.as_ref().map(|_| match total {
        1 => "1 team".to_string(),
        n => format!("{n} teams"),
    });
    let filtered = !search.read().is_empty() || !state.read().is_empty();
    let empty = if filtered {
        rsx! { EmptyState { title: "No matching teams", body: "Change the search or status filter.", icon: IconName::Search } }
    } else {
        rsx! { EmptyState {
            title: "No teams yet",
            body: "Create a team for each group that shares models and a budget. Keys belong to a team.",
            action: rsx! { Link { class: "button primary", to: Resource::Teams.create(), "Create team" } },
        } }
    };
    rsx! {
        PageHeader {
            title: "Teams",
            subtitle: "Teams group people and keys, grant models and carry a monthly spend limit.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Teams.create(), Icon { name: IconName::Plus } "Create team" }
            },
        }
        FilterBar { count,
            SearchInput { label: "Search names, IDs or models", value: search(), oninput: move |t| search.set(t) }
            FilterSelect { label: "Status", all: "All statuses", value: state(),
                options: vec![("active".into(), "Active".into()), ("archived".into(), "Archived".into())],
                onchange: move |v| { state.set(v); page.set(1); } }
        }
        DataTable {
            error,
            onretry: move |_| list.restart(),
            label: "Teams",
            columns: columns(),
            rows,
            onopen: move |row: TeamRow| { navigator().push(Resource::Teams.detail(&row.id)); },
            actions: move |row: TeamRow| row_actions(row, pending),
            empty,
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
        if let Some(target) = pending() {
            Archive { target, onclose: move |_| pending.set(None), ondone: move |_| list.restart() }
        }
    }
}

fn row_actions(row: TeamRow, mut pending: Signal<Option<Target>>) -> Element {
    let target = Target {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version,
        archived: row.archived,
    };
    let (label, icon, danger) = if row.archived {
        ("Restore", IconName::Play, false)
    } else {
        ("Archive", IconName::Archive, false)
    };
    rsx! {
        RowActions {
            name: row.name.clone(),
            edit: Resource::Teams.edit(&row.id),
            menu: vec![MenuItem {
                label: label.into(),
                icon,
                danger,
                onselect: Callback::new(move |_| pending.set(Some(target.clone()))),
            }],
        }
    }
}
