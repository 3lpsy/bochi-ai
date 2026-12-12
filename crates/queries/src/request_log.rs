use crate::fields::{contains_text, field, flag, request_time, sum};
use bochi_ai_orm::record;
use bochi_ai_wire_usage::{
    RequestLogListData, RequestLogListParams, RequestLogSummaryData, RequestLogTotalsData,
    RequestOutcomeFilter,
};
use sea_orm::{
    ColumnTrait, Condition, DatabaseConnection, DbErr, EntityTrait, ExprTrait, FromQueryResult,
    QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
    sea_query::{Expr, Func},
};

#[derive(FromQueryResult)]
struct RequestRow {
    request_id: String,
    created_at: Option<String>,
    model: Option<String>,
    status: Option<i64>,
    duration_ms: Option<i64>,
    team: Option<String>,
    key: Option<String>,
    outcome: Option<String>,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    spend_micros: Option<i64>,
    served_by_plan: Option<bool>,
}

/// The count and sums of every row the filters match. A sum over no rows is null.
#[derive(FromQueryResult)]
struct Totals {
    requests: i64,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    spend_micros: Option<i64>,
    plan_requests: Option<i64>,
}

fn julianday(at: chrono::DateTime<chrono::Utc>) -> Expr {
    Func::cust("julianday")
        .arg(Expr::val(at.to_rfc3339()))
        .into()
}

pub async fn request_logs(
    db: &DatabaseConnection,
    params: &RequestLogListParams,
) -> Result<RequestLogListData, DbErr> {
    if !params.is_valid() {
        return Err(DbErr::Custom("invalid request log parameters".into()));
    }
    let mut query = record::Entity::find().filter(record::Column::Kind.eq("requests"));
    if let Some(id) = &params.request_id {
        query = query.filter(record::Column::Id.eq(id));
    }
    if let Some(team) = &params.team {
        query = query.filter(field("$.team").eq(team));
    }
    if let Some(model) = &params.model {
        query = query.filter(field("$.model").eq(model));
    }
    if let Some(key) = &params.key {
        query = query.filter(field("$.key").eq(key));
    }
    if let Some(account) = &params.account {
        query = query.filter(field("$.account").eq(account));
    }
    if let Some(since) = params.since {
        query = query.filter(request_time().gte(julianday(since)));
    }
    if let Some(until) = params.until {
        query = query.filter(request_time().lt(julianday(until)));
    }
    if let Some(outcome) = params.outcome {
        let value = field("$.outcome");
        query = query.filter(match outcome {
            RequestOutcomeFilter::Succeeded => value.eq("Succeeded"),
            RequestOutcomeFilter::Failed => value.ne("Succeeded"),
        });
    }
    if !params.search.is_empty() {
        let mut matches =
            Condition::any().add(contains_text(Expr::col(record::Column::Id), &params.search));
        for path in ["$.model", "$.team", "$.key", "$.path", "$.outcome"] {
            matches = matches.add(contains_text(field(path), &params.search));
        }
        query = query.filter(matches);
    }
    let tx = db.begin().await?;
    let plan: Expr = Expr::case(flag("$.served_by_plan"), 1).finally(0).into();
    let totals = query
        .clone()
        .select_only()
        .column_as(record::Column::Id.count(), "requests")
        .column_as(sum("$.input_tokens"), "input_tokens")
        .column_as(sum("$.output_tokens"), "output_tokens")
        .column_as(sum("$.spend_micros"), "spend_micros")
        .column_as(plan.sum(), "plan_requests")
        .into_model::<Totals>()
        .one(&tx)
        .await?
        .ok_or_else(|| DbErr::Custom("request totals returned no row".into()))?;
    let rows = query
        .select_only()
        .column_as(record::Column::Id, "request_id")
        .column_as(field("$.created_at"), "created_at")
        .column_as(field("$.model"), "model")
        .column_as(field("$.team"), "team")
        .column_as(field("$.key"), "key")
        .column_as(field("$.outcome"), "outcome")
        .column_as(field("$.status"), "status")
        .column_as(field("$.duration_ms"), "duration_ms")
        .column_as(field("$.input_tokens"), "input_tokens")
        .column_as(field("$.output_tokens"), "output_tokens")
        .column_as(field("$.spend_micros"), "spend_micros")
        .column_as(field("$.served_by_plan"), "served_by_plan")
        .order_by_desc(request_time())
        .order_by_desc(record::Column::Id)
        .offset(((params.page - 1) * params.page_size) as u64)
        .limit(params.page_size as u64)
        .into_model::<RequestRow>()
        .all(&tx)
        .await?;
    tx.commit().await?;
    let items = rows
        .into_iter()
        .map(|row| RequestLogSummaryData {
            request_id: row.request_id,
            created_at: row
                .created_at
                .and_then(|at| chrono::DateTime::parse_from_rfc3339(&at).ok())
                .map(|at| at.to_utc()),
            model: row.model,
            team: row.team,
            key: row.key,
            outcome: row.outcome,
            status: row.status,
            duration_ms: row.duration_ms,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            spend_micros: row.spend_micros,
            served_by_plan: row.served_by_plan.unwrap_or(false),
        })
        .collect();
    Ok(RequestLogListData {
        items,
        page: params.page,
        page_size: params.page_size,
        total: u64::try_from(totals.requests).unwrap_or(0),
        totals: RequestLogTotalsData {
            input_tokens: totals.input_tokens.unwrap_or(0),
            output_tokens: totals.output_tokens.unwrap_or(0),
            spend_micros: totals.spend_micros.unwrap_or(0),
            plan_requests: totals.plan_requests.unwrap_or(0),
        },
    })
}
