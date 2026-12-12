use crate::{
    fields::{field, request_time},
    paging::counted,
};
use bochi_ai_orm::record;
use bochi_ai_wire_usage::{SpendEntryData, SpendReportData};
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, DatabaseConnection, DbErr, EntityTrait, ExprTrait, QueryFilter, QueryOrder,
    sea_query::Func,
};
use serde_json::Value;

#[derive(Default)]
pub struct SpendFilter<'a> {
    pub key: Option<&'a str>,
    pub team: Option<&'a str>,
    pub session: Option<&'a str>,
    pub from: Option<NaiveDate>,
    pub through: Option<NaiveDate>,
}
pub async fn spend_report(
    db: &DatabaseConnection,
    filters: SpendFilter<'_>,
    page: usize,
    size: usize,
) -> Result<SpendReportData, DbErr> {
    let mut query = record::Entity::find().filter(record::Column::Kind.eq("requests"));
    for (path, id) in [
        ("$.key", filters.key),
        ("$.team", filters.team),
        ("$.session_id", filters.session),
    ] {
        if let Some(id) = id {
            query = query.filter(field(path).eq(id));
        }
    }
    let midnight = |date: NaiveDate| Func::cust("julianday").arg(date.to_string());
    if let Some(from) = filters.from {
        query = query.filter(request_time().gte(midnight(from)));
    }
    if let Some(through) = filters.through {
        query = query
            .filter(request_time().lt(sea_orm::sea_query::Expr::from(midnight(through)).add(1)));
    }
    let ordered = query
        .order_by_desc(request_time())
        .order_by_desc(record::Column::Id);
    let (rows, total) = counted(db, ordered, page, size).await?;
    Ok(SpendReportData {
        items: rows.into_iter().map(spend_entry).collect(),
        total,
        page,
        page_size: size,
    })
}
fn spend_entry(row: record::Model) -> SpendEntryData {
    let data = row.data;
    let string = |name: &str| data.get(name).and_then(Value::as_str).map(str::to_owned);
    let input = data["input_tokens"].as_i64();
    let output = data["output_tokens"].as_i64();
    SpendEntryData {
        request_id: row.id,
        key_id: string("key"),
        team_id: string("team"),
        model: string("model"),
        status: data["status"]
            .as_u64()
            .and_then(|code| u16::try_from(code).ok()),
        created_at: string("created_at"),
        session_id: string("session_id"),
        total_tokens: input
            .unwrap_or_default()
            .saturating_add(output.unwrap_or_default()),
        spend_micros: data["spend_micros"].as_i64().unwrap_or_default(),
        input_tokens: input,
        output_tokens: output,
        cached_tokens: data["cached_tokens"].as_i64(),
    }
}
