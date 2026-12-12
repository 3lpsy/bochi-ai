use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_queries::UsageFilter;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_usage::TrafficOverviewParams;
use bochi_ai_wire_usage::UsageListParams;
use bochi_ai_wire_usage::{TrafficOverviewData, UsageReportData};
use chrono::Utc;

pub async fn usage(
    State(s): State<RecordStore>,
    Query(q): Query<UsageListParams>,
) -> Result<Json<UsageReportData>, Error> {
    let through = q.end_date.unwrap_or_else(|| Utc::now().date_naive());
    let from = q
        .start_date
        .or_else(|| through.checked_sub_days(chrono::Days::new(6)))
        .ok_or(Error::bad("invalid usage date range"))?;
    if from > through
        || (through - from).num_days() > bochi_ai_queries::MAX_USAGE_DAYS
        || through.succ_opt().is_none()
    {
        return Err(Error::bad("invalid usage date range"));
    }
    if [&q.team, &q.key, &q.model]
        .into_iter()
        .flatten()
        .any(|id| !bochi_ai_wire_meta::is_valid_id(id))
    {
        return Err(Error::bad("invalid usage filter"));
    }
    let filter = UsageFilter {
        from,
        through,
        team: q.team.as_deref(),
        key: q.key.as_deref(),
        model: q.model.as_deref(),
    };
    let rows = bochi_ai_queries::usage(s.db(), filter)
        .await
        .map_err(|_| Error::database())?;
    Ok(Json(UsageReportData { rows }))
}

pub async fn overview(
    State(s): State<RecordStore>,
    Query(q): Query<TrafficOverviewParams>,
) -> Result<Json<TrafficOverviewData>, Error> {
    let minutes = q.minutes.unwrap_or(20);
    if !(1..=1440).contains(&minutes) {
        return Err(Error::bad("invalid traffic window"));
    }
    Ok(Json(
        bochi_ai_queries::overview(s.db(), Utc::now(), minutes as u32)
            .await
            .map_err(|_| Error::database())?,
    ))
}
