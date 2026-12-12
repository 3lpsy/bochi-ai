use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_access::{Access, AccessError, ReadScope};
use bochi_ai_queries::{SpendFilter, spend_report};
use bochi_ai_wire_usage::SpendLogListParams;

use bochi_ai_wire_usage::{
    SpendEntryData, SpendLogData, SpendLogListData, SpendReportData, SpendReportParams,
};
use chrono::{DateTime, NaiveDate, Utc};

fn date(v: &str) -> Result<NaiveDate, AccessError> {
    NaiveDate::parse_from_str(v, "%Y-%m-%d")
        .or_else(|_| DateTime::parse_from_rfc3339(v).map(|d| d.with_timezone(&Utc).date_naive()))
        .map_err(|_| AccessError::Invalid("date"))
}
pub async fn logs(
    State(a): State<Access>,
    headers: axum::http::HeaderMap,
    Query(q): Query<SpendLogListParams>,
) -> Result<Json<SpendLogListData>, AccessError> {
    let (page, limit) = q
        .page
        .bounds()
        .map_err(|_| AccessError::Invalid("pagination"))?;
    let start = q.start_date.as_deref().map(date).transpose()?;
    let end = q.end_date.as_deref().map(date).transpose()?;
    let params = SpendReportParams {
        key_id: q.api_key,
        team_id: q.team_id,
        session_id: q.session_id,
        from: start,
        through: end,
        page,
        page_size: limit,
    };
    let report = scoped(&a, &headers, params).await?;
    Ok(Json(SpendLogListData {
        data: report.items.into_iter().map(legacy_entry).collect(),
        total: report.total,
        total_pages: report.total.div_ceil(limit as u64),
        page,
        page_size: limit,
    }))
}

fn legacy_entry(row: SpendEntryData) -> SpendLogData {
    SpendLogData {
        request_id: row.request_id,
        api_key: row.key_id,
        team_id: row.team_id,
        model: row.model,
        status: row.status,
        start_time: row.created_at,
        session_id: row.session_id,
        total_tokens: row.total_tokens,
        spend: row.spend_micros as f64 / 1_000_000.0,
        prompt_tokens: row.input_tokens,
        completion_tokens: row.output_tokens,
        cache_read_input_tokens: row.cached_tokens,
    }
}
pub async fn report(
    State(access): State<Access>,
    headers: axum::http::HeaderMap,
    Query(params): Query<SpendReportParams>,
) -> Result<Json<SpendReportData>, AccessError> {
    if !(1..=1_000_000).contains(&params.page) || !(1..=100).contains(&params.page_size) {
        return Err(AccessError::Invalid("pagination"));
    }
    if let Some(id) = params.key_id.as_deref() {
        bochi_ai_access::key_management::validate_key_id(id)?;
    }
    if let Some(id) = params.team_id.as_deref() {
        bochi_ai_access::validate_id(id)?;
    }
    scoped(&access, &headers, params).await.map(Json)
}
async fn scoped(
    a: &Access,
    headers: &axum::http::HeaderMap,
    q: SpendReportParams,
) -> Result<SpendReportData, AccessError> {
    if q.from.zip(q.through).is_some_and(|(s, e)| s > e) {
        return Err(AccessError::Invalid("date range"));
    }
    let scope = ReadScope::read(a, headers).await?;
    let team = scope.team(q.team_id)?;
    let key = scope.key(a, q.key_id.as_deref()).await?.map(|r| r.id);
    if q.session_id
        .as_deref()
        .is_some_and(|s| !bochi_ai_wire_meta::is_valid_id(s))
    {
        return Err(AccessError::Invalid("session identifier"));
    }
    let filters = SpendFilter {
        key: key.as_deref(),
        team: team.as_deref(),
        session: q.session_id.as_deref(),
        from: q.from,
        through: q.through,
    };
    Ok(spend_report(a.store().db(), filters, q.page, q.page_size).await?)
}
