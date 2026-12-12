use super::csv::{download, usage_csv};
use super::date_range::custom_days;
use super::lookups::{self, Names};
use super::usage_columns::columns;
use super::usage_report::{Group, Metric, breakdown, daily};
use bochi_ai_webui_format::{charge, number};
use bochi_ai_webui_kit_chart::BarChart;
use bochi_ai_webui_kit_core::{
    EmptyState, ErrorState, Icon, IconName, PageHeader, StatCard, StatGrid, now,
};
use bochi_ai_webui_kit_form::{Choice, DateRange, Segmented};
use bochi_ai_webui_kit_table::{DataTable, FilterSelect, use_query_state};
use bochi_ai_wire_usage::DailyUsageData;
use chrono::{Datelike, Days, NaiveDate};
use dioxus::prelude::*;

/// Date range presets; editing either date switches to `custom`, which reads `from` and `to`.
fn preset_range(preset: &str, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let back = |days: u64| {
        today
            .checked_sub_days(Days::new(days - 1))
            .map(|start| (start, today))
    };
    match preset {
        "7d" => back(7),
        "30d" => back(30),
        "90d" => back(90),
        "mtd" => today.with_day(1).map(|start| (start, today)),
        _ => None,
    }
}

fn presets() -> Vec<Choice> {
    [
        ("7d", "7 days"),
        ("30d", "30 days"),
        ("90d", "90 days"),
        ("mtd", "Month to date"),
    ]
    .into_iter()
    .map(|(v, l)| Choice::new(v, l))
    .collect()
}

/// The range in effect: a preset's days, or the custom `from` and `to`.
fn effective_range(preset: &str, from: &str, to: &str, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    preset_range(preset, today).unwrap_or_else(|| custom_days(from, to, today, 30))
}

/// `/usage`: daily totals over a date range, a breakdown by team, key or model, and CSV export.
/// The range, team, grouping and metric live in the URL query.
#[component]
pub fn Usage() -> Element {
    let today = now().date_naive();
    let mut preset = use_query_state("range", "30d".to_string());
    let mut from = use_query_state("from", String::new());
    let mut to = use_query_state("to", String::new());
    let mut team = use_query_state("team", String::new());
    let mut key = use_query_state("key", String::new());
    let mut model = use_query_state("model", String::new());
    let mut group = use_query_state("by", Group::Team);
    let mut metric = use_query_state("metric", Metric::Requests);
    let range = use_memo(move || effective_range(&preset(), &from(), &to(), now().date_naive()));
    let mut names_read = use_resource(lookups::names);
    let mut data = use_resource(move || {
        let (start, end) = range();
        async move { bochi_ai_webui_client_usage::usage(start, end).await }
    });
    let names: Names = names_read.read().clone().unwrap_or_default();
    let (start, end) = range();
    let loaded = data.read().clone();
    let rows: Vec<DailyUsageData> = match &loaded {
        Some(Ok(report)) => report
            .rows
            .iter()
            .filter(|r| team.read().is_empty() || r.team == *team.read())
            .filter(|r| key.read().is_empty() || r.key == *key.read())
            .filter(|r| model.read().is_empty() || r.model == *model.read())
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let export = rows.clone();
    let sum = |f: fn(&DailyUsageData) -> i64| rows.iter().map(f).sum::<i64>();
    let tiles = [
        ("Requests", number(sum(|r| r.requests))),
        ("Input tokens", number(sum(|r| r.input_tokens))),
        ("Output tokens", number(sum(|r| r.output_tokens))),
        (
            "Spend",
            charge(sum(|r| r.spend_micros), sum(|r| r.plan_requests) > 0),
        ),
    ];
    let by = group();
    let table = loaded.as_ref().and_then(|r| r.as_ref().ok()).map(|_| {
        breakdown(&rows, by, metric(), |id| match by {
            Group::Team => names.team(id),
            Group::Key => names.key(id),
            Group::Model => id.to_owned(),
        })
    });
    rsx! {
        PageHeader {
            title: "Usage",
            subtitle: "Requests, tokens and spend per day, from the usage ledger.",
            actions: rsx! {
                button {
                    class: "button",
                    r#type: "button",
                    disabled: export.is_empty(),
                    onclick: move |_| download(&format!("bochi-usage-{start}-{end}.csv"), &usage_csv(&export)),
                    Icon { name: IconName::Download }
                    "Export CSV"
                }
            },
        }
        div { class: "range-bar",
            Segmented {
                label: "Date range",
                value: preset(),
                options: presets(),
                onchange: move |v: String| {
                    from.set(String::new());
                    to.set(String::new());
                    preset.set(v);
                },
            }
            DateRange {
                start,
                end,
                today,
                onchange: move |(s, e): (NaiveDate, NaiveDate)| {
                    from.set(s.to_string());
                    to.set(e.to_string());
                    preset.set("custom".into());
                },
            }
            div { class: "filters",
                FilterSelect { label: "Team", all: "All teams", value: team(), options: names.team_options(), onchange: move |v| team.set(v) }
                FilterSelect { label: "Key", all: "All keys", value: key(), options: names.key_options(), onchange: move |v| key.set(v) }
                FilterSelect { label: "Model", all: "All models", value: model(), options: names.model_options(), onchange: move |v| model.set(v) }
            }
        }
        bochi_ai_webui_lookup_retry::LookupRetry { error: names.failure(), shown: true, onretry: move |_| names_read.restart() }
        if let Some(Err(e)) = &loaded {
            ErrorState { message: e.to_string(), onretry: move |_| data.restart() }
        } else {
        StatGrid {
            for (label, value) in tiles {
                StatCard { key: "{label}", label, value: loaded.is_some().then_some(value) }
            }
        }
        section { class: "chart-panel",
            div { class: "section-bar",
                h2 { "{metric().label()} per day" }
                Segmented {
                    label: "Chart metric",
                    value: metric().to_string(),
                    options: Metric::ALL.into_iter().map(|m| Choice::new(m.to_string(), m.label())).collect::<Vec<_>>(),
                    onchange: move |v: String| metric.set(v.parse().unwrap_or(Metric::Requests)),
                }
            }
            BarChart { label: format!("{} per day, {start} to {end}", metric().label()), bars: daily(&rows, metric(), start, end), unit: metric().unit() }
        }
        div { class: "section-bar",
            h2 { "Breakdown" }
            Segmented {
                label: "Group by",
                value: by.to_string(),
                options: Group::ALL.into_iter().map(|g| Choice::new(g.to_string(), g.label())).collect::<Vec<_>>(),
                onchange: move |v: String| group.set(v.parse().unwrap_or(Group::Team)),
            }
        }
        DataTable {
            label: "Usage breakdown",
            columns: columns(by.label()),
            rows: table,
            empty: rsx! { EmptyState { title: "No usage in this range", body: "Pick a longer range or clear a filter.", icon: IconName::Search } },
        }
        }
    }
}
