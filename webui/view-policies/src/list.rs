use super::delete::{DeletePolicy, Target};
use super::{columns::columns, row::PolicyRow};
use bochi_ai_webui_client_records::policies;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, PageHeader};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, MenuItem, RowActions, SearchInput, use_query_state,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/policies`: every team policy with its limits and switches.
#[component]
pub(crate) fn PolicyList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut pending = use_signal(|| None::<Target>);
    let mut loaded = use_resource(policies::all);
    let teams = use_resource(super::lookups::team_names);
    let names = teams
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let query = search.read().trim().to_lowercase();
    let (error, rows) = match &*loaded.read() {
        None => (None, None),
        Some(Err(error)) => (Some(error.to_string()), None),
        Some(Ok(items)) => {
            let rows = items
                .iter()
                .cloned()
                .map(|record| PolicyRow::new(record, &names))
                .filter(|row| {
                    query.is_empty()
                        || row.team.to_lowercase().contains(&query)
                        || row.id.to_lowercase().contains(&query)
                })
                .collect::<Vec<_>>();
            (None, Some(rows))
        }
    };
    let count = rows.as_ref().map(|rows| match rows.len() {
        1 => "1 policy".to_string(),
        n => format!("{n} policies"),
    });
    let empty = if query.is_empty() {
        rsx! {
            EmptyState {
                title: "No policies yet",
                body: "Teams without a policy use the gateway defaults. Add one to set a team's rate limits.",
                action: rsx! { Link { class: "button primary", to: Resource::Policies.create(), "Create policy" } },
            }
        }
    } else {
        rsx! { EmptyState { title: "No matching policies", body: "Change the search to see more policies.", icon: IconName::Search } }
    };
    rsx! {
        PageHeader {
            title: "Policies",
            subtitle: "Rate limits and safety switches for every key of a team.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Policies.create(),
                    Icon { name: IconName::Plus }
                    "Create policy"
                }
            },
        }
        FilterBar { count,
            SearchInput { label: "Search teams", value: search(), oninput: move |text| search.set(text) }
        }
        DataTable {
            error,
            onretry: move |_| loaded.restart(),
            label: "Policies",
            columns: columns(),
            rows,
            onopen: move |row: PolicyRow| { navigator().push(Resource::Policies.detail(&row.id)); },
            actions: move |row: PolicyRow| row_actions(row, pending),
            empty,
        }
        if let Some(target) = pending() {
            DeletePolicy { target, onclose: move |_| pending.set(None), ondone: move |_| loaded.restart() }
        }
    }
}

fn row_actions(row: PolicyRow, mut pending: Signal<Option<Target>>) -> Element {
    let target = Target {
        id: row.id.clone(),
        team: row.team.clone(),
        version: row.version,
    };
    rsx! {
        RowActions {
            name: row.team.clone(),
            edit: Resource::Policies.edit(&row.id),
            menu: vec![MenuItem {
                label: "Delete".into(),
                icon: IconName::Trash,
                danger: true,
                onselect: Callback::new(move |_| pending.set(Some(target.clone()))),
            }],
        }
    }
}
