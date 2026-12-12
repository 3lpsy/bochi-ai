use super::command::{Command, ModelCommand, Target};
use super::{columns::columns, lookups, row::ModelRow, test::TestDrawer};
use bochi_ai_webui_client_records::models;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, PageHeader};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, FilterSelect, MenuItem, RowActions, SearchInput, use_query_state,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/models`: every alias clients can call, with its route, limits and prices.
#[component]
pub(crate) fn ModelList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut kind = use_query_state("target", String::new());
    let mut pending = use_signal(|| None::<(Target, Command)>);
    let testing = use_signal(|| None::<String>);
    let mut list = use_resource(models::choices);
    let names = use_resource(lookups::destinations);
    let names = names
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let (error, rows) = match &*list.read() {
        None => (None, None),
        Some(Err(error)) => (Some(error.to_string()), None),
        Some(Ok(items)) => {
            let needle = search.read().trim().to_lowercase();
            let rows = items
                .iter()
                .cloned()
                .map(|record| ModelRow::new(record, &names))
                .filter(|row| {
                    needle.is_empty()
                        || [&row.id, &row.model.upstream_model, &row.target_name]
                            .iter()
                            .any(|t| t.to_lowercase().contains(&needle))
                })
                .filter(|row| {
                    kind.read().is_empty()
                        || row
                            .target
                            .as_ref()
                            .is_some_and(|t| t.kind().code() == *kind.read())
                })
                .collect::<Vec<_>>();
            (None, Some(rows))
        }
    };
    let filtered = !search.read().is_empty() || !kind.read().is_empty();
    let count = rows.as_ref().map(|rows| match rows.len() {
        1 => "1 model".to_string(),
        n => format!("{n} models"),
    });
    let empty = if filtered {
        rsx! { EmptyState { title: "No matching models", body: "Change the search or filters to see more models.", icon: IconName::Search } }
    } else {
        rsx! {
            EmptyState {
                title: "No models yet",
                body: "A model is the name clients call. It routes to a provider or a subscription pool.",
                action: rsx! { Link { class: "button primary", to: Resource::Models.create(), "Create model" } },
            }
        }
    };
    rsx! {
        PageHeader {
            title: "Models",
            subtitle: "The names clients call, where each one routes, and what it costs.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Models.create(), Icon { name: IconName::Plus } "Create model" }
            },
        }
        FilterBar { count,
            SearchInput { label: "Search models", value: search(), oninput: move |text| search.set(text) }
            FilterSelect { label: "Target", all: "All targets", value: kind(),
                options: vec![("provider".into(), "Providers".into()), ("pool".into(), "Subscription pools".into())],
                onchange: move |v| kind.set(v) }
        }
        DataTable {
            error,
            onretry: move |_| list.restart(),
            label: "Models",
            columns: columns(),
            rows,
            onopen: move |row: ModelRow| { navigator().push(Resource::Models.detail(&row.id)); },
            actions: move |row: ModelRow| row_actions(row, pending, testing),
            empty,
        }
        if let Some((target, command)) = pending() {
            ModelCommand { target, command, onclose: move |_| pending.set(None), ondone: move |_| list.restart() }
        }
        if let Some(model) = testing() {
            TestDrawer { model, onclose: move |_| { let mut t = testing; t.set(None); } }
        }
    }
}

fn row_actions(
    row: ModelRow,
    mut pending: Signal<Option<(Target, Command)>>,
    mut testing: Signal<Option<String>>,
) -> Element {
    let target = Target {
        id: row.id.clone(),
        version: row.version,
        model: row.model.clone(),
    };
    let item = |label: &str, icon: IconName, danger: bool, command: Command| {
        let target = target.clone();
        MenuItem {
            label: label.into(),
            icon,
            danger,
            onselect: Callback::new(move |_| pending.set(Some((target.clone(), command)))),
        }
    };
    let id = row.id.clone();
    let test = MenuItem {
        label: "Send a test request".into(),
        icon: IconName::Play,
        danger: false,
        onselect: Callback::new(move |_| testing.set(Some(id.clone()))),
    };
    let toggle = if row.model.enabled {
        item("Pause", IconName::Pause, false, Command::Disable)
    } else {
        item("Resume", IconName::Play, false, Command::Enable)
    };
    rsx! {
        RowActions {
            name: row.id.clone(),
            edit: Resource::Models.edit(&row.id),
            menu: vec![test, toggle, item("Delete", IconName::Trash, true, Command::Delete)],
        }
    }
}
