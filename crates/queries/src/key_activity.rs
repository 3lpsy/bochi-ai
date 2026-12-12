use crate::fields::{field, request_time};
use bochi_ai_orm::record;
use chrono::{DateTime, Utc};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DbErr, EntityTrait, ExprTrait, QueryFilter, QuerySelect,
    TransactionTrait,
};
use std::collections::HashMap;

const KEY_CHUNK: usize = 500;

/// The newest retained request per key via grouped SQLite aggregation over `request_key_time`.
pub async fn last_used(
    db: &DatabaseConnection,
    keys: &[&str],
) -> Result<HashMap<String, DateTime<Utc>>, DbErr> {
    if keys.is_empty() {
        return Ok(HashMap::new());
    }
    if keys.len() > 1000 {
        return Err(DbErr::Custom("too many keys".into()));
    }
    let tx = db.begin().await?;
    let mut found = HashMap::new();
    for chunk in keys.chunks(KEY_CHUNK) {
        // SQLite binds bare columns in a MAX() aggregate query to the row holding the maximum.
        let rows: Vec<(Option<String>, Option<String>, Option<f64>)> = record::Entity::find()
            .filter(record::Column::Kind.eq("requests"))
            .filter(field("$.key").is_in(chunk.iter().copied()))
            .select_only()
            .column_as(field("$.key"), "key_id")
            .column_as(field("$.created_at"), "created_at")
            .column_as(request_time().max(), "newest")
            .group_by(field("$.key"))
            .into_tuple()
            .all(&tx)
            .await?;
        for (key, created_at, _) in rows {
            if let (Some(key), Some(text)) = (key, created_at)
                && let Ok(at) = DateTime::parse_from_rfc3339(&text)
            {
                found.insert(key, at.with_timezone(&Utc));
            }
        }
    }
    tx.commit().await?;
    Ok(found)
}
