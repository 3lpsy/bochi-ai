use bochi_ai_wire_directory::native::{BudgetData, BudgetPeriod, BudgetRowData, DirectoryPageData};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_usage::BudgetPreviewData;
use serde_json::json;

use super::common::{record, ts};

pub const SAMPLE_BUDGET_ID: &str = "engineering-monthly";

pub fn budgets_page() -> DirectoryPageData<BudgetRowData> {
    let items = vec![
        budget_detail(),
        record(
            "product-monthly",
            1,
            BudgetRowData {
                budget: BudgetData {
                    name: Some("Product monthly".to_owned()),
                    period: BudgetPeriod::Monthly,
                    max_budget_micros: Some(50_000_000),
                    soft_budget_micros: Some(40_000_000),
                    archived: false,
                },
                keys: 1,
                teams: 1,
                top_spend_micros: 3_100_000,
            },
        ),
        record(
            "search-monthly",
            1,
            BudgetRowData {
                budget: BudgetData {
                    name: Some("Search monthly".to_owned()),
                    period: BudgetPeriod::Monthly,
                    max_budget_micros: Some(25_000_000),
                    soft_budget_micros: Some(20_000_000),
                    archived: false,
                },
                keys: 2,
                teams: 1,
                top_spend_micros: 7_420_000,
            },
        ),
    ];
    let total = items.len() as u64;
    DirectoryPageData {
        items,
        page: 1,
        page_size: 50,
        total,
    }
}

pub fn budget_detail() -> RecordData<BudgetRowData> {
    record(
        SAMPLE_BUDGET_ID,
        2,
        BudgetRowData {
            budget: BudgetData {
                name: Some("Engineering monthly".to_owned()),
                period: BudgetPeriod::Monthly,
                max_budget_micros: Some(60_000_000),
                soft_budget_micros: Some(50_000_000),
                archived: false,
            },
            keys: 2,
            teams: 1,
            top_spend_micros: 40_960_000,
        },
    )
}

pub fn budget_alerts() -> Vec<RecordData> {
    vec![record(
        "alert-2026-12-engineering",
        1,
        json!({
            "month": "2026-12",
            "scope": "team",
            "scope_id": "engineering",
            "budget_id": SAMPLE_BUDGET_ID,
            "threshold_micros": 50_000_000,
            "spent_micros": 51_480_000,
            "created_at": ts(-7_200).to_rfc3339()
        }),
    )]
}

pub fn budget_preview() -> BudgetPreviewData {
    BudgetPreviewData {
        allowed: true,
        key_spent_micros: 34_860_000,
        key_held_micros: 0,
        team_spent_micros: 40_960_000,
        team_held_micros: 0,
        key_limit_micros: Some(60_000_000),
        team_limit_micros: Some(60_000_000),
    }
}

pub fn budget_preview_refused() -> BudgetPreviewData {
    BudgetPreviewData {
        allowed: false,
        key_spent_micros: 59_500_000,
        key_held_micros: 250_000,
        team_spent_micros: 59_500_000,
        team_held_micros: 250_000,
        key_limit_micros: Some(60_000_000),
        team_limit_micros: Some(60_000_000),
    }
}
