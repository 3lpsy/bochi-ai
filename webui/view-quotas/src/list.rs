use super::account::Account;
use super::windows::WindowBars;
use bochi_ai_webui_client_records::subscriptions;
use bochi_ai_webui_kit_core::{
    EmptyState, Icon, IconName, PageHeader, StatusBadge, Time, now, use_toaster,
};
use bochi_ai_webui_kit_table::{Column, DataTable, FilterBar, SearchInput, use_query_state};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/quotas`: every subscription account's quota windows, then the week's resets.
#[component]
pub(crate) fn QuotaList() -> Element {
    let toaster = use_toaster();
    let mut accounts = use_resource(super::named::load);
    let mut search = use_query_state("q", String::new());
    let mut busy = use_signal(String::new);
    let at = now();
    let (error, rows, all) = match &*accounts.read() {
        None => (None, None, Vec::new()),
        Some(Err(e)) => (Some(e.to_string()), None, Vec::new()),
        Some(Ok(list)) => {
            let query = search.read().clone();
            let rows = list
                .iter()
                .filter(|a| a.matches(&query))
                .map(|a| Account::new(a, at))
                .collect::<Vec<_>>();
            (None, Some(rows), list.clone())
        }
    };
    let count = rows.as_ref().map(|r| match r.len() {
        1 => "1 account".to_string(),
        n => format!("{n} accounts"),
    });
    let check = move |row: Account| {
        if !row.can_check_quota {
            return rsx! {};
        }
        let id = row.id.clone();
        let name = row.name.clone();
        let busy_now = !busy.read().is_empty();
        rsx! {
            div { class: "row-actions", onclick: move |e| e.stop_propagation(),
                button { class: "icon-button", r#type: "button", title: "Check now", aria_label: "Check {name} now", disabled: busy_now,
                    onclick: {
                        let id = id.clone();
                        move |_| {
                            let id = id.clone();
                            async move {
                                busy.set(id.clone());
                                match subscriptions::check_quota(&id).await {
                                    Ok(_) => { toaster.success("Quota checked"); accounts.restart(); }
                                    Err(e) => toaster.error(e.to_string()),
                                }
                                busy.set(String::new());
                            }
                        }
                    },
                    Icon { name: IconName::Rotate }
                }
            }
        }
    };
    let filtered = !search.read().is_empty();
    let empty = if filtered {
        rsx! { EmptyState {
            title: "No matching accounts",
            body: "Change the search to see more accounts.",
            icon: IconName::Search,
        } }
    } else {
        rsx! { EmptyState {
            title: "No subscription accounts",
            body: "Connect a Claude or ChatGPT subscription and its quota windows appear here.",
            action: rsx! { Link { class: "button primary", to: Resource::Subscriptions.list(), "Go to subscriptions" } },
        } }
    };
    rsx! {
        PageHeader {
            title: Resource::Quotas.plural(),
            subtitle: "What each subscription account has left before the provider stops it, and when that resets.",
            actions: rsx! { Link { class: "button", to: Resource::Subscriptions.list(), "Manage subscriptions" } },
        }
        FilterBar { count,
            SearchInput { label: "Search names or emails", value: search(), oninput: move |t| search.set(t) }
        }
        DataTable {
            error,
            onretry: move |_| accounts.restart(),
            label: Resource::Quotas.plural(),
            columns: columns(),
            rows,
            onopen: move |row: Account| { navigator().push(Resource::Quotas.detail(&row.id)); },
            actions: check,
            empty,
        }
        if !all.is_empty() {
            super::timeline::Timeline { accounts: all, query: search() }
        }
    }
}

fn columns() -> Vec<Column<Account>> {
    vec![
        Column::new("account", "Account", |a: &Account| rsx! {
            div { class: "cell-stack",
                Link { class: "row-title", to: Resource::Quotas.detail(&a.id), "{a.name}" }
                if let Some(error) = &a.error { span { class: "field-error", title: "{error}", "Last check failed" } }
            }
        })
        .sorted(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        Column::new("windows", "Windows", |a: &Account| rsx! { WindowBars { windows: a.windows.clone(), compact: true } })
            .sorted(|a, b| a.tightest().unwrap_or(f64::INFINITY).total_cmp(&b.tightest().unwrap_or(f64::INFINITY))),
        Column::new("state", "Credential", |a: &Account| rsx! { StatusBadge { tone: a.state.0, label: a.state.1.clone() } }),
        Column::new("checked", "Checked", |a: &Account| rsx! { Time { at: a.checked_at, never: "Never" } })
            .sorted(|a, b| a.checked_at.cmp(&b.checked_at)),
    ]
}
