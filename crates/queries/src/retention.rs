use crate::fields::{field, request_time};
use bochi_ai_orm::record;
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, ExprTrait, QueryFilter,
    QueryOrder, QuerySelect, QueryTrait,
    sea_query::{Expr, Func},
};

const BATCH_SIZE: u64 = 500;

pub enum Expiry {
    Session,
    PendingLogin,
    Response,
}
impl Expiry {
    fn kind(self) -> &'static str {
        match self {
            Self::Session => "sessions",
            Self::PendingLogin => "oidc_pending",
            Self::Response => "response_history",
        }
    }
}
pub async fn expire(db: &impl ConnectionTrait, scope: Expiry, epoch: i64) -> Result<(), DbErr> {
    let kind = scope.kind();
    loop {
        let ids = record::Entity::find()
            .select_only()
            .column(record::Column::Id)
            .filter(record::Column::Kind.eq(kind))
            .filter(field("$.expires").lte(epoch))
            .order_by_asc(record::Column::Id)
            .limit(BATCH_SIZE)
            .into_query();
        let removed = record::Entity::delete_many()
            .filter(record::Column::Kind.eq(kind))
            .filter(record::Column::Id.in_subquery(ids))
            .exec(db)
            .await?;
        if removed.rows_affected < BATCH_SIZE {
            return Ok(());
        }
    }
}

/// Evict the oldest expiring rows above `keep` so bounded login tables never lock out new entries.
pub async fn evict_oldest_expiring(
    db: &impl ConnectionTrait,
    scope: Expiry,
    keep: u64,
) -> Result<u64, DbErr> {
    let kind = scope.kind();
    let total = crate::count(db, kind).await?;
    if total <= keep {
        return Ok(0);
    }
    let excess = total - keep;
    let oldest = record::Entity::find()
        .select_only()
        .column(record::Column::Id)
        .filter(record::Column::Kind.eq(kind))
        .order_by_asc(field("$.expires"))
        .order_by_asc(record::Column::Id)
        .limit(excess)
        .into_query();
    let removed = record::Entity::delete_many()
        .filter(record::Column::Kind.eq(kind))
        .filter(record::Column::Id.in_subquery(oldest))
        .exec(db)
        .await?;
    Ok(removed.rows_affected)
}

pub enum History {
    Request,
    DailyUsage,
}
pub async fn prune_before(
    db: &impl ConnectionTrait,
    scope: History,
    cutoff: NaiveDate,
) -> Result<(), DbErr> {
    let (kind, stamp, bound, order) = match scope {
        History::Request => (
            "requests",
            request_time(),
            Expr::from(Func::cust("julianday").arg(cutoff.to_string())),
            request_time(),
        ),
        History::DailyUsage => (
            "usage",
            Expr::col(record::Column::Id),
            Expr::val(format!("{cutoff}/")),
            Expr::col(record::Column::Id),
        ),
    };
    // Each autocommit takes the writer for at most one batch. The subquery and delete share a snapshot.
    loop {
        let ids = record::Entity::find()
            .select_only()
            .column(record::Column::Id)
            .filter(record::Column::Kind.eq(kind))
            .filter(stamp.clone().lt(bound.clone()))
            .order_by_asc(order.clone())
            .limit(BATCH_SIZE)
            .into_query();
        let removed = record::Entity::delete_many()
            .filter(record::Column::Kind.eq(kind))
            .filter(record::Column::Id.in_subquery(ids))
            .exec(db)
            .await?;
        if removed.rows_affected < BATCH_SIZE {
            return Ok(());
        }
    }
}

/// Remove settled reservations older than `before` in bounded batches so `records` stays compact.
pub async fn prune_settled_reservations(
    db: &impl ConnectionTrait,
    before: DateTime<Utc>,
) -> Result<u64, DbErr> {
    let cutoff = Expr::from(Func::cust("julianday").arg(before.to_rfc3339()));
    let mut deleted = 0;
    loop {
        let age = Condition::any()
            .add(field("$.created_at").is_null())
            .add(field("$.created_at").eq(""))
            .add(request_time().lt(cutoff.clone()));
        let ids = record::Entity::find()
            .select_only()
            .column(record::Column::Id)
            .filter(record::Column::Kind.eq("reservations"))
            .filter(field("$.settled").is_not_null())
            .filter(age)
            .order_by_asc(record::Column::Id)
            .limit(BATCH_SIZE)
            .into_query();
        let removed = record::Entity::delete_many()
            .filter(record::Column::Kind.eq("reservations"))
            .filter(record::Column::Id.in_subquery(ids))
            .exec(db)
            .await?;
        deleted += removed.rows_affected;
        if removed.rows_affected < BATCH_SIZE {
            return Ok(deleted);
        }
    }
}
