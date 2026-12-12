use bochi_ai_webui_client::{ApiError, get, get_with_params, segment};
use bochi_ai_wire_audit::{AuditEventListData, AuditEventListParams};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_usage::{
    BudgetPreviewData, BudgetPreviewParams, RequestLogDetailData, RequestLogListData,
    RequestLogListParams, SpendReportData, SpendReportParams, TrafficOverviewData,
    TrafficOverviewParams, UsageListParams, UsageReportData,
};
use chrono::NaiveDate;

pub async fn overview(minutes: u32) -> Result<TrafficOverviewData, ApiError> {
    get_with_params(
        "/api/admin/overview",
        &TrafficOverviewParams {
            minutes: Some(i64::from(minutes)),
        },
    )
    .await
}
pub async fn usage(start: NaiveDate, end: NaiveDate) -> Result<UsageReportData, ApiError> {
    let params = UsageListParams {
        start_date: Some(start),
        end_date: Some(end),
        ..Default::default()
    };
    get_with_params("/api/admin/usage", &params).await
}
/// Daily usage rows for one filter, such as a single key.
pub async fn usage_filtered(params: &UsageListParams) -> Result<UsageReportData, ApiError> {
    get_with_params("/api/admin/usage", params).await
}
pub async fn spend(page: usize, page_size: usize) -> Result<SpendReportData, ApiError> {
    let params = SpendReportParams {
        page,
        page_size,
        ..Default::default()
    };
    get_with_params("/api/spend", &params).await
}
pub async fn budget_preview(params: &BudgetPreviewParams) -> Result<BudgetPreviewData, ApiError> {
    get_with_params("/api/admin/budget-preview", params).await
}

pub async fn request_logs(params: &RequestLogListParams) -> Result<RequestLogListData, ApiError> {
    get_with_params("/api/admin/requests", params).await
}

pub async fn audit_events(params: &AuditEventListParams) -> Result<AuditEventListData, ApiError> {
    get_with_params("/api/admin/audit", params).await
}

pub async fn request_detail(id: &str) -> Result<RecordData<RequestLogDetailData>, ApiError> {
    get(&format!("/api/admin/records/requests/{}", segment(id))).await
}
