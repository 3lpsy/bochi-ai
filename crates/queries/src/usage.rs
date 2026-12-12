use crate::fields::field;
use bochi_ai_orm::record;
use bochi_ai_wire_usage::DailyUsageData;
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbErr, EntityTrait, ExprTrait, QueryFilter, QueryOrder,
    QuerySelect,
};

pub const MAX_USAGE_DAYS: i64 = 366;
pub const MAX_USAGE_ROWS: u64 = 10_000;

pub struct UsageFilter<'a> {
    pub from: NaiveDate,
    pub through: NaiveDate,
    pub key: Option<&'a str>,
    pub team: Option<&'a str>,
    pub model: Option<&'a str>,
}
pub async fn usage(
    db: &impl ConnectionTrait,
    f: UsageFilter<'_>,
) -> Result<Vec<DailyUsageData>, DbErr> {
    if f.from > f.through || (f.through - f.from).num_days() > MAX_USAGE_DAYS {
        return Err(DbErr::Custom("invalid usage date range".into()));
    }
    let after = f
        .through
        .succ_opt()
        .ok_or_else(|| DbErr::Custom("invalid end date".into()))?;
    // Aggregate IDs start with the ISO date, so both bounds use the records primary key.
    let mut query = record::Entity::find()
        .filter(record::Column::Kind.eq("usage"))
        .filter(record::Column::Id.gte(format!("{}/", f.from)))
        .filter(record::Column::Id.lt(format!("{after}/")));
    for (path, id) in [("$.team", f.team), ("$.key", f.key), ("$.model", f.model)] {
        if let Some(id) = id {
            query = query.filter(field(path).eq(id));
        }
    }
    query
        .order_by_asc(record::Column::Id)
        .limit(MAX_USAGE_ROWS)
        .all(db)
        .await?
        .into_iter()
        .map(|r| {
            serde_json::from_value(r.data)
                .map_err(|_| DbErr::Type("invalid stored daily usage".into()))
        })
        .collect()
}
