use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_access::{Access, AccessError};
use bochi_ai_wire_usage::{BudgetPreviewData, BudgetPreviewParams};

pub async fn budget_preview(
    State(a): State<Access>,
    Query(input): Query<BudgetPreviewParams>,
) -> Result<Json<BudgetPreviewData>, AccessError> {
    Ok(Json(
        a.preview_budget(&input.key, input.estimate_micros).await?,
    ))
}
