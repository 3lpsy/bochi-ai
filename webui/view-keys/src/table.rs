use super::command::{Command, KeyCommand, Target};
use super::status::{StatusView, code, parse};
use super::{columns::columns, row::KeyRow};
use bochi_ai_webui_client_records::keys;
use bochi_ai_webui_kit_core::{EmptyState, IconName, IconName as I};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, FilterSelect, MenuItem, Pager, RowActions, SearchInput, use_query_state,
    use_search,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_keys::{KeyStatus, native::VirtualKeyListParams};
use dioxus::prelude::*;

const PAGE_SIZE: usize = 50;

/// Which keys a table shows. Team, budget and user pages pass their own ID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyScope {
    pub team_id: Option<String>,
    pub budget_id: Option<String>,
    pub user_id: Option<String>,
}

/// Keys of one team, budget or owner, with search, a status filter and row actions.
#[component]
pub fn KeyTable(scope: KeyScope) -> Element {
    rsx! { KeyBrowser { scope, team_filter: false } }
}

/// The key table with its filter bar and pager. Filters run on the server.
#[component]
pub(crate) fn KeyBrowser(scope: KeyScope, team_filter: bool) -> Element {
    // Detail pages embed this table beside others, so its query keys get a prefix there.
    let [q, at, by_team, by_status] = if team_filter {
        ["q", "page", "team", "status"]
    } else {
        ["keys_q", "keys_page", "keys_team", "keys_status"]
    };
    let mut search = use_query_state(q, String::new());
    let mut page = use_query_state(at, 1_usize);
    let mut team = use_query_state(by_team, String::new());
    let mut status = use_query_state(by_status, String::new());
    let mut pending = use_signal(|| None::<(Target, Command)>);
    let applied = use_search(search, page);
    let fixed = use_signal(|| scope.clone());
    let mut keys = use_resource(move || {
        let scope = fixed();
        let params = VirtualKeyListParams {
            page: page(),
            page_size: PAGE_SIZE,
            search: applied(),
            team_id: scope
                .team_id
                .or_else(|| Some(team()).filter(|t| !t.is_empty())),
            status: parse(&status()),
            budget_id: scope.budget_id,
            user_id: scope.user_id,
        };
        async move { keys::list(&params).await }
    });
    let teams = use_resource(super::lookups::team_names);
    let names = teams
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let (total, error, rows) = match &*keys.read() {
        None => (0, None, None),
        Some(Err(error)) => (0, Some(error.to_string()), None),
        Some(Ok(found)) => {
            let rows = found
                .items
                .iter()
                .cloned()
                .map(|record| KeyRow::new(record, &names))
                .collect::<Vec<_>>();
            (found.total, None, Some(rows))
        }
    };
    let filtered =
        !search.read().is_empty() || !team.read().is_empty() || !status.read().is_empty();
    let count = rows.as_ref().map(|_| match total {
        1 => "1 key".to_string(),
        n => format!("{n} keys"),
    });
    let team_options = names
        .iter()
        .map(|(id, name)| (id.clone(), name.clone()))
        .collect::<Vec<_>>();
    let status_options = KeyStatus::ALL
        .iter()
        .map(|s| (code(*s).to_string(), s.label().to_string()))
        .collect::<Vec<_>>();
    let empty = if filtered {
        rsx! { EmptyState { title: "No matching keys", body: "Change the search or filters to see more keys.", icon: I::Search } }
    } else {
        rsx! {
            EmptyState {
                title: "No virtual keys yet",
                body: "Create a key for each app so its usage, grants and spend stay separate.",
                icon: I::Key,
                action: rsx! { Link { class: "button primary", to: Resource::Keys.create(), "Create virtual key" } },
            }
        }
    };
    rsx! {
        FilterBar { count,
            SearchInput { label: "Search aliases or IDs", value: search(), oninput: move |text| search.set(text) }
            if team_filter {
                FilterSelect { label: "Team", all: "All teams", value: team(), options: team_options,
                    onchange: move |v| { team.set(v); page.set(1); } }
            }
            FilterSelect { label: "Status", all: "All statuses", value: status(), options: status_options,
                onchange: move |v| { status.set(v); page.set(1); } }
        }
        DataTable {
            error,
            onretry: move |_| keys.restart(),
            label: "Virtual keys",
            columns: columns(team_filter),
            rows,
            onopen: move |row: KeyRow| { navigator().push(Resource::Keys.detail(&row.id)); },
            actions: move |row: KeyRow| row_actions(row, pending),
            empty,
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
        if let Some((target, command)) = pending() {
            KeyCommand {
                target,
                command,
                onclose: move |_| pending.set(None),
                ondone: move |_| keys.restart(),
            }
        }
    }
}

fn row_actions(row: KeyRow, mut pending: Signal<Option<(Target, Command)>>) -> Element {
    if row.status.is_final() {
        return rsx! {};
    }
    let target = Target {
        id: row.id.clone(),
        alias: row.alias.clone(),
        version: row.version,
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
    let toggle = if row.status == KeyStatus::Disabled {
        item("Enable", IconName::Play, false, Command::Enable)
    } else {
        item("Disable", IconName::Pause, false, Command::Disable)
    };
    rsx! {
        RowActions {
            name: row.alias.clone(),
            edit: Resource::Keys.edit(&row.id),
            menu: vec![
                item("Rotate secret", IconName::Rotate, false, Command::Rotate),
                toggle,
                item("Revoke", IconName::Trash, true, Command::Revoke),
            ],
        }
    }
}
