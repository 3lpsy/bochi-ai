use super::archive::{Archive, Target};
use super::columns::{display_name, model_labels, status};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::teams;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, SpendMeter,
    StatusBadge, Tabs,
};
use bochi_ai_webui_kit_table::{HeaderActions, MenuItem, use_tab_route};
use bochi_ai_webui_paths::{Resource, tab_index, tab_value};
use bochi_ai_webui_view_keys::{KeyScope, KeyTable};
use dioxus::prelude::*;

const TABS: [&str; 4] = ["Members", "Virtual keys", "Spend", "Settings"];

/// `/teams/:id`: status and actions, then Members, Keys, Spend and Settings tabs.
#[component]
pub(crate) fn TeamDetail(id: String) -> Element {
    let lookup = id.clone();
    let mut team = use_resource(move || {
        let id = lookup.clone();
        async move { teams::get_one(&id).await }
    });
    let budgets = use_resource(super::lookups::budget_facts);
    let mut tab_param = use_tab_route();
    let tab = move || tab_index(&TABS, &tab_param());
    let mut pending = use_signal(|| None::<Target>);
    let crumbs = |label: &str| {
        vec![
            Crumb::link("Teams", Resource::Teams.list()),
            Crumb::here(label),
        ]
    };
    let read = team.read();
    let record = match &*read {
        None => {
            return rsx! {
                PageHeader { title: "Team", crumbs: crumbs("Loading") }
                div { class: "facts-row", for _ in 0..4 { div { Skeleton {} } } }
            };
        }
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! {
                PageHeader { title: "Team", crumbs: crumbs("Not found") }
                EmptyState {
                    title: "Team not found",
                    body: "No team has the ID {id}.",
                    action: rsx! { Link { class: "button", to: Resource::Teams.list(), "Back to teams" } },
                }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                PageHeader { title: "Team", crumbs: crumbs("Error") }
                ErrorState { message: error.to_string(), onretry: move |_| team.restart() }
            };
        }
        Some(Ok(record)) => record.clone(),
    };
    let data = &record.data.team;
    let name = display_name(&data.name, &record.id);
    let (tone, label) = status(data.blocked);
    let budget = data.budget_id.as_ref().map(|budget_id| {
        budgets
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|all| all.get(budget_id).cloned())
            .unwrap_or_else(|| super::lookups::BudgetFacts {
                id: budget_id.clone(),
                name: budget_id.clone(),
                cap: None,
            })
    });
    let effective_limit =
        effective_cap(data.max_budget_micros, budget.as_ref().and_then(|b| b.cap));
    let budget_link = budget.map(|b| (b.id, b.name));
    let target = Target {
        id: record.id.clone(),
        name: name.clone(),
        version: record.version,
        archived: data.blocked,
    };
    let archived = data.blocked;
    rsx! {
        PageHeader {
            title: name.clone(),
            crumbs: crumbs(&name),
            aside: rsx! { StatusBadge { tone, label } },
            actions: rsx! {
                HeaderActions {
                    primary: rsx! { Link { class: "button primary", to: Resource::Teams.edit(&record.id), Icon { name: IconName::Pencil } "Edit" } },
                    menu: vec![if archived {
                        MenuItem::new("Restore", IconName::Play, move |_| pending.set(Some(target.clone())))
                    } else {
                        MenuItem::new("Archive", IconName::Archive, move |_| pending.set(Some(target.clone()))).danger()
                    }],
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Team ID" } dd { Id { value: record.id.clone(), head: 16 } } }
            div { dt { "Members" } dd { "{data.members.len()}" } }
            div { dt { "Spend this month" } dd { SpendMeter { used: record.data.spend_micros, limit: effective_limit } } }
            div { dt { "Budget" } dd {
                match budget_link.clone() {
                    Some((budget_id, shown)) => rsx! { Link { to: Resource::Budgets.detail(&budget_id), "{shown}" } },
                    None => rsx! { span { class: "muted", "None" } },
                }
            } }
        }
        Tabs { labels: TABS.to_vec(), active: tab(), onselect: move |i| tab_param.set(tab_value(&TABS, i)) }
        div { role: "tabpanel",
            match tab() {
                0 => rsx! { super::members::Members { team: record.clone(), onchange: move |_| team.restart() } },
                1 => rsx! { KeyTable { scope: KeyScope { team_id: Some(record.id.clone()), ..Default::default() } } },
                2 => rsx! { super::spend::TeamSpend { id: record.id.clone(), spend: record.data.spend_micros, limit: effective_limit } },
                _ => rsx! { super::settings::Settings { id: record.id.clone(), name: name.clone(), models: model_labels(&data.models), limit: data.max_budget_micros, budget: budget_link } },
            }
        }
        if let Some(target) = pending() {
            Archive { target, onclose: move |_| pending.set(None), ondone: move |_| team.restart() }
        }
    }
}

/// The cap that stops the team first: the lower of its monthly limit and its budget's cap.
fn effective_cap(limit: Option<i64>, budget: Option<i64>) -> Option<i64> {
    match (limit, budget) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::effective_cap;

    #[test]
    fn effective_cap_uses_the_lower_of_team_and_budget_limits() {
        assert_eq!(effective_cap(Some(60), Some(25)), Some(25));
        assert_eq!(effective_cap(Some(20), Some(25)), Some(20));
        assert_eq!(effective_cap(None, Some(25)), Some(25));
        assert_eq!(effective_cap(Some(60), None), Some(60));
        assert_eq!(effective_cap(None, None), None);
    }
}
