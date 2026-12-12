use super::delete::{DeletePool, Target};
use super::{columns::columns, row::PoolRow};
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, PageHeader};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, MenuItem, RowActions, SearchInput, use_query_state,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/pools`: groups of subscription accounts that models route to as one target.
#[component]
pub(crate) fn PoolList() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut pending = use_signal(|| None::<Target>);
    let mut records = use_resource(pools::choices);
    let providers = use_resource(super::lookups::providers);
    let names = providers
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
                .map(|record| PoolRow::new(record, &names))
                .filter(|row| {
                    query.is_empty()
                        || [&row.id, &row.name, &row.provider]
                            .iter()
                            .any(|t| t.to_lowercase().contains(&query))
                })
                .collect::<Vec<_>>();
            (None, Some(rows))
        }
    };
    let count = rows.as_ref().map(|rows| match rows.len() {
        1 => "1 pool".to_string(),
        n => format!("{n} pools"),
    });
    let empty = if search.read().is_empty() {
        rsx! {
            EmptyState {
                title: "No pools yet",
                body: "A pool spreads requests across subscription accounts on the same plan and skips any that run out.",
                action: rsx! { Link { class: "button primary", to: Resource::Pools.create(), "Create pool" } },
            }
        }
    } else {
        rsx! { EmptyState { title: "No matching pools", body: "Change the search to see more pools.", icon: IconName::Search } }
    };
    rsx! {
        PageHeader {
            title: "Pools",
            subtitle: "Subscription accounts balanced as one model target.",
            actions: rsx! { Link { class: "button primary", to: Resource::Pools.create(), Icon { name: IconName::Plus } "Create pool" } },
        }
        FilterBar { count,
            SearchInput { label: "Search pools", value: search(), oninput: move |text| search.set(text) }
        }
        DataTable {
            error,
            onretry: move |_| records.restart(),
            label: "Pools",
            columns: columns(),
            rows,
            onopen: move |row: PoolRow| { navigator().push(Resource::Pools.detail(&row.id)); },
            actions: move |row: PoolRow| rsx! {
                RowActions {
                    name: row.name.clone(),
                    edit: Resource::Pools.edit(&row.id),
                    menu: vec![MenuItem {
                        label: "Delete".into(),
                        icon: IconName::Trash,
                        danger: true,
                        onselect: Callback::new(move |_| pending.set(Some(Target { id: row.id.clone(), name: row.name.clone(), version: row.version }))),
                    }],
                }
            },
            empty,
        }
        if let Some(target) = pending() {
            DeletePool { target, onclose: move |_| pending.set(None), ondone: move |_| records.restart() }
        }
    }
}
