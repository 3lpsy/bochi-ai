use crate::fields::{contains_text, field};
use bochi_ai_orm::record;
use bochi_ai_wire_meta::RecordData;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, ExprTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect,
};

pub async fn count(db: &impl ConnectionTrait, kind: &str) -> Result<u64, DbErr> {
    record::Entity::find()
        .filter(record::Column::Kind.eq(kind))
        .count(db)
        .await
}
pub async fn page(
    db: &impl ConnectionTrait,
    kind: &str,
    limit: u64,
    offset: u64,
    search: Option<&str>,
) -> Result<Vec<RecordData>, DbErr> {
    if !(1..=1000).contains(&limit) {
        return Err(DbErr::Custom(
            "record page limit outside 1 through 1000".into(),
        ));
    }
    // SQLite offsets are signed. Every larger offset lies past the last possible row.
    if offset > i64::MAX as u64 {
        return Ok(Vec::new());
    }
    let mut query = record::Entity::find().filter(record::Column::Kind.eq(kind));
    if let Some(text) = search {
        query = query.filter(
            Condition::any()
                .add(contains_text(Expr::col(record::Column::Id), text))
                .add(contains_text(Expr::col(record::Column::Data), text)),
        );
    }
    let rows = query
        .order_by_desc(record::Column::Id)
        .offset(offset)
        .limit(limit)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(RecordData::from).collect())
}
pub async fn unsettled(
    db: &impl ConnectionTrait,
    after: Option<&str>,
    limit: u64,
) -> Result<Vec<RecordData>, DbErr> {
    if !(1..=500).contains(&limit) {
        return Err(DbErr::Custom(
            "reservation page limit outside 1 through 500".into(),
        ));
    }
    let mut query = record::Entity::find()
        .filter(record::Column::Kind.eq("reservations"))
        .filter(field("$.settled").is_null());
    if let Some(id) = after {
        query = query.filter(record::Column::Id.gt(id));
    }
    let rows = query
        .order_by_asc(record::Column::Id)
        .limit(limit)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(RecordData::from).collect())
}

/// A deployment can be addressed by its external ID or its model alias.
pub async fn deployment_bindings(
    db: &impl ConnectionTrait,
    id: &str,
) -> Result<Vec<RecordData>, DbErr> {
    let rows = record::Entity::find()
        .filter(record::Column::Kind.eq("deployment_ids"))
        .filter(
            Condition::any()
                .add(record::Column::Id.eq(id))
                .add(field("$.alias").eq(id)),
        )
        .all(db)
        .await?;
    Ok(rows.into_iter().map(RecordData::from).collect())
}

/// Read one batch of the subscription accounts affected by a provider identity change.
pub async fn subscription_accounts_for_provider(
    db: &impl ConnectionTrait,
    provider: &str,
    after: Option<&str>,
) -> Result<Vec<RecordData>, DbErr> {
    let mut query = record::Entity::find()
        .filter(record::Column::Kind.eq("subscriptions"))
        .filter(field("$.provider").eq(provider));
    if let Some(after) = after {
        query = query.filter(record::Column::Id.gt(after));
    }
    let rows = query
        .order_by_asc(record::Column::Id)
        .limit(128)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(RecordData::from).collect())
}
