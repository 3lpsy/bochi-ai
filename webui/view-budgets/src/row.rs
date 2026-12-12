use bochi_ai_webui_format::money;
use bochi_ai_webui_kit_core::{Id, SpendMeter, StatusBadge, Tone};
use bochi_ai_webui_kit_table::{Column, TableRow};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::BudgetRowData;
use bochi_ai_wire_meta::RecordData;
use dioxus::prelude::*;

/// What one budget row and the detail header show.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BudgetRow {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub cap: Option<i64>,
    pub alert: Option<i64>,
    pub keys: u64,
    pub teams: u64,
    pub top: i64,
    pub archived: bool,
}
impl TableRow for BudgetRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}
impl From<RecordData<BudgetRowData>> for BudgetRow {
    fn from(record: RecordData<BudgetRowData>) -> Self {
        let row = record.data;
        Self {
            name: row
                .budget
                .name
                .clone()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| record.id.clone()),
            id: record.id,
            version: record.version,
            cap: row.budget.max_budget_micros,
            alert: row.budget.soft_budget_micros,
            keys: row.keys,
            teams: row.teams,
            top: row.top_spend_micros,
            archived: row.budget.archived,
        }
    }
}
impl BudgetRow {
    /// "2 keys · 1 team", or "Nothing yet".
    pub(crate) fn applies_to(&self) -> String {
        let plural = |n: u64, one: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {one}s")
            }
        };
        match (self.keys, self.teams) {
            (0, 0) => "Nothing yet".into(),
            (k, 0) => plural(k, "key"),
            (0, t) => plural(t, "team"),
            (k, t) => format!("{} · {}", plural(k, "key"), plural(t, "team")),
        }
    }
}

pub(crate) const fn status(archived: bool) -> (Tone, &'static str) {
    if archived {
        (Tone::Neutral, "Archived")
    } else {
        (Tone::Good, "Active")
    }
}
pub(crate) fn amount(micros: Option<i64>) -> String {
    micros.map_or_else(|| "None".into(), money)
}

pub(crate) fn columns() -> Vec<Column<BudgetRow>> {
    vec![
        Column::new("budget", "Budget", |b: &BudgetRow| {
            rsx! {
                div { class: "cell-stack",
                    Link { class: "row-title", to: Resource::Budgets.detail(&b.id), "{b.name}" }
                    if b.name != b.id {
                        Id { value: b.id.clone() }
                    }
                }
            }
        }),
        Column::new("cap", "Cap", |b: &BudgetRow| rsx! { "{amount(b.cap)}" }).end(),
        Column::new(
            "alert",
            "Alert at",
            |b: &BudgetRow| rsx! { "{amount(b.alert)}" },
        )
        .end(),
        Column::new(
            "applies",
            "Applies to",
            |b: &BudgetRow| rsx! { "{b.applies_to()}" },
        ),
        Column::new("top", "Highest use", |b: &BudgetRow| {
            rsx! {
                div { title: "The key or team closest to the cap this month",
                    SpendMeter { used: b.top, limit: b.cap }
                }
            }
        }),
        Column::new("status", "Status", |b: &BudgetRow| {
            let (tone, label) = status(b.archived);
            rsx! { StatusBadge { tone, label } }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::BudgetRow;

    #[test]
    fn applies_to_names_keys_and_teams() {
        let mut row = BudgetRow {
            id: "r".into(),
            version: 1,
            name: "R".into(),
            cap: None,
            alert: None,
            keys: 0,
            teams: 0,
            top: 0,
            archived: false,
        };
        assert_eq!(row.applies_to(), "Nothing yet");
        row.keys = 2;
        assert_eq!(row.applies_to(), "2 keys");
        row.teams = 1;
        assert_eq!(row.applies_to(), "2 keys · 1 team");
    }
}
