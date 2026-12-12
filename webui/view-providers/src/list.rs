use super::command::{Command, ProviderCommand, Target, test_connection};
use super::{columns::columns, row::ProviderRow};
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, PageHeader, Toaster, use_toaster};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, MenuItem, RowActions, SearchInput, use_query_state,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/providers`: every upstream the gateway can send requests to.
#[component]
pub(crate) fn ProviderList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut pending = use_signal(|| None::<(Target, Command)>);
    let toaster = use_toaster();
    let mut records = use_resource(providers::choices);
    let catalog = use_resource(providers::catalog);
    let tiles = catalog
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let (error, rows) = match &*records.read() {
        None => (None, None),
        Some(Err(error)) => (Some(error.to_string()), None),
        Some(Ok(items)) => {
            let query = search.read().trim().to_lowercase();
            let rows = items
                .iter()
                .cloned()
                .map(|record| ProviderRow::new(record, &tiles))
                .filter(|row| {
                    query.is_empty()
                        || [&row.id, &row.name, &row.catalog]
                            .iter()
                            .any(|t| t.to_lowercase().contains(&query))
                })
                .collect::<Vec<_>>();
            (None, Some(rows))
        }
    };
    let count = rows.as_ref().map(|rows| match rows.len() {
        1 => "1 provider".to_string(),
        n => format!("{n} providers"),
    });
    let empty = if search.read().is_empty() {
        rsx! {
            EmptyState {
                title: "No providers yet",
                body: "A provider is an upstream such as the Anthropic API, a subscription or a local server. Models route to one.",
                action: rsx! { Link { class: "button primary", to: Resource::Providers.create(), "Create provider" } },
            }
        }
    } else {
        rsx! { EmptyState { title: "No matching providers", body: "Change the search to see more providers.", icon: IconName::Search } }
    };
    rsx! {
        PageHeader {
            title: "Providers",
            subtitle: "Upstreams the gateway sends requests to, with their endpoint and credential.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Providers.create(), Icon { name: IconName::Plus } "Create provider" }
            },
        }
        FilterBar { count,
            SearchInput { label: "Search providers", value: search(), oninput: move |text| search.set(text) }
        }
        DataTable {
            error,
            onretry: move |_| records.restart(),
            label: "Providers",
            columns: columns(),
            rows,
            onopen: move |row: ProviderRow| { navigator().push(Resource::Providers.detail(&row.id)); },
            actions: move |row: ProviderRow| row_actions(row, pending, toaster),
            empty,
        }
        if let Some((target, command)) = pending() {
            ProviderCommand { target, command, onclose: move |_| pending.set(None), ondone: move |_| records.restart() }
        }
    }
}

fn row_actions(
    row: ProviderRow,
    mut pending: Signal<Option<(Target, Command)>>,
    toaster: Toaster,
) -> Element {
    let target = Target {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version,
    };
    let open = |label: &str, icon, danger, command| {
        let target = target.clone();
        MenuItem {
            label: label.into(),
            icon,
            danger,
            onselect: Callback::new(move |_| pending.set(Some((target.clone(), command)))),
        }
    };
    let (id, name) = (row.id.clone(), row.name.clone());
    let mut menu = vec![MenuItem {
        label: "Test connection".into(),
        icon: IconName::Play,
        danger: false,
        onselect: Callback::new(move |_| {
            spawn(test_connection(id.clone(), name.clone(), toaster));
        }),
    }];
    if row.has_key {
        menu.push(open("Set API key", IconName::Key, false, Command::SetKey));
    }
    menu.push(open("Delete", IconName::Trash, true, Command::Delete));
    rsx! { RowActions { name: row.name.clone(), edit: Resource::Providers.edit(&row.id), menu } }
}
