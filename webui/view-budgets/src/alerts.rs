use bochi_ai_webui_client_records::{lookups, records};
use bochi_ai_webui_format::{EMPTY, money};
use bochi_ai_webui_kit_table::{Column, DataTable, TableRow};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
struct Alert {
    id: String,
    month: String,
    team: bool,
    scope_id: String,
    scope_name: String,
    /// Older alerts were stored before they named their budget.
    budget: Option<String>,
    budget_name: String,
    threshold: i64,
    spent: i64,
    created: String,
}
impl TableRow for Alert {
    fn key(&self) -> String {
        self.id.clone()
    }
}

/// ID to display name for budgets, teams and keys; a failed read leaves the IDs showing.
#[derive(Clone, Default, PartialEq)]
struct Names {
    budgets: BTreeMap<String, String>,
    teams: BTreeMap<String, String>,
    keys: BTreeMap<String, String>,
}

async fn names() -> Names {
    let budgets = lookups::budgets().await.unwrap_or_default();
    let teams = lookups::teams().await.unwrap_or_default();
    let keys = lookups::all_keys(None).await.unwrap_or_default();
    Names {
        budgets: budgets
            .into_iter()
            .filter_map(|b| Some((b.id, b.data.name?)))
            .collect(),
        teams: teams.into_iter().map(|t| (t.id, t.data.name)).collect(),
        keys: keys
            .into_iter()
            .map(|k| (k.data.key.key_id, k.data.key.key_alias))
            .collect(),
    }
}

fn named(map: &BTreeMap<String, String>, id: &str) -> String {
    map.get(id)
        .filter(|n| !n.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| id.to_owned())
}

/// The 25 newest alert-threshold crossings; shown only when there are any.
#[component]
pub(crate) fn RecentAlerts() -> Element {
    let alerts = use_resource(|| records("budget_alerts"));
    let lookup = use_resource(names);
    let names = lookup.read().clone().unwrap_or_default();
    let Some(Ok(found)) = &*alerts.read() else {
        return rsx! {};
    };
    let mut rows = found
        .iter()
        .map(|row| {
            let team = row.data["scope"] == "team";
            let scope_id = row.data["scope_id"].as_str().unwrap_or_default().to_owned();
            let budget = row.data["budget_id"].as_str().map(str::to_owned);
            Alert {
                id: row.id.clone(),
                month: row.data["month"].as_str().unwrap_or_default().to_owned(),
                team,
                scope_name: named(if team { &names.teams } else { &names.keys }, &scope_id),
                scope_id,
                budget_name: budget
                    .as_deref()
                    .map(|id| named(&names.budgets, id))
                    .unwrap_or_default(),
                budget,
                threshold: row.data["threshold_micros"].as_i64().unwrap_or_default(),
                spent: row.data["spent_micros"].as_i64().unwrap_or_default(),
                created: row.data["created_at"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            }
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return rsx! {};
    }
    rows.sort_by(|a, b| b.created.cmp(&a.created));
    rows.truncate(25);
    rsx! {
        h2 { class: "section-title", "Recent alerts" }
        DataTable {
            label: "Recent alerts",
            columns: vec![
                Column::new("month", "Month", |a: &Alert| rsx! { "{a.month}" }),
                Column::new("budget", "Budget", |a: &Alert| match &a.budget {
                    Some(id) => rsx! { Link { class: "row-title", to: Resource::Budgets.detail(id), "{a.budget_name}" } },
                    None => rsx! { span { class: "muted", "{EMPTY}" } },
                }),
                Column::new("scope", "Crossed by", |a: &Alert| {
                    let to = if a.team { Resource::Teams.detail(&a.scope_id) } else { Resource::Keys.detail(&a.scope_id) };
                    rsx! {
                        span { span { class: "muted", if a.team { "Team " } else { "Key " } } Link { class: "row-title", to, "{a.scope_name}" } }
                    }
                }),
                Column::new("threshold", "Alert at", |a: &Alert| rsx! { "{money(a.threshold)}" }).end(),
                Column::new("spent", "Spent", |a: &Alert| rsx! { "{money(a.spent)}" }).end(),
            ],
            rows: Some(rows),
            empty: rsx! {},
        }
    }
}
