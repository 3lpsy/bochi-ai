use super::archive::{Archive, Target};
use super::row::{BudgetRow, amount, status};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::budgets;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge, Tabs,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value};
use bochi_ai_webui_view_keys::{KeyScope, KeyTable};
use dioxus::prelude::*;

const TABS: [&str; 2] = ["Virtual keys", "Teams"];

/// `/budgets/:id`: the policy, then the keys and teams it caps with their spend.
#[component]
pub(crate) fn BudgetDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut budget = use_resource(move || {
        let id = lookup.clone();
        async move { budgets::get_one(&id).await }
    });
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut pending = use_signal(|| None::<Target>);
    let mut testing = use_signal(|| false);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Budgets", Resource::Budgets.list()),
            Crumb::here(label),
        ]
    };
    let row = match &*budget.read() {
        None => {
            return rsx! {
                PageHeader { title: "Budget", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Budget", crumbs: crumbs("Not found") }
                EmptyState {
                    title: "Budget not found",
                    body: "No budget has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Budgets.list(), "Back to budgets" } },
                }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "Budget", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| budget.restart() }
            };
        }
        Some(Ok(record)) => BudgetRow::from(record.clone()),
    };
    let (tone, label) = status(row.archived);
    let target = Target {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version,
        archived: row.archived,
    };
    rsx! {
        PageHeader {
            title: row.name.clone(),
            crumbs: crumbs(&row.name),
            aside: rsx! { StatusBadge { tone, label } },
            actions: rsx! {
                HeaderActions {
                    secondary: vec![MenuItem::new("Test a charge", IconName::Info, move |_| testing.set(true))],
                    primary: rsx! { Link { class: "button primary", to: Resource::Budgets.edit(&row.id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![if row.archived {
                        MenuItem::new("Restore", IconName::Play, move |_| pending.set(Some(target.clone())))
                    } else {
                        MenuItem::new("Archive", IconName::Archive, move |_| pending.set(Some(target.clone()))).danger()
                    }],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Budget ID" } dd { Id { value: row.id.clone(), head: 16 } } }
            div { dt { "Period" } dd { "Monthly" } }
            div { dt { "Cap" } dd { "{amount(row.cap)}" } }
            div { dt { "Alert at" } dd { "{amount(row.alert)}" } }
            div { dt { "Applies to" } dd { "{row.applies_to()}" } }
        }
        Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |i| tab_param.set(tab_value(&TABS, i)) }
        div { role: "tabpanel",
            if tab() == 0 {
                KeyTable { scope: KeyScope { budget_id: Some(row.id.clone()), ..Default::default() } }
            } else {
                super::capped::CappedTeams { budget_id: row.id.clone(), cap: row.cap }
            }
        }
        if testing() {
            super::test_charge::TestCharge { onclose: move |_| testing.set(false) }
        }
        if let Some(target) = pending() {
            Archive { target, onclose: move |_| pending.set(None), ondone: move |_| budget.restart() }
        }
    }
}
