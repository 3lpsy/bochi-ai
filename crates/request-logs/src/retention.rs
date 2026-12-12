use crate::capture::DAY;
use bochi_ai_orm::request_capture::{Column as C, Entity};
use bochi_ai_record_store::{RecordStore, StoreError};
use sea_orm::{
    ColumnTrait, Condition, DatabaseTransaction, EntityTrait, ExprTrait, QueryFilter, QueryOrder,
    QuerySelect,
    sea_query::{Expr, Func},
};

const TIGHTEN_BATCH: u64 = 500;

async fn tighten_batch(
    tx: &DatabaseTransaction,
    model: Option<&str>,
    archive: i64,
    prune: i64,
    after_id: i64,
) -> Result<Option<i64>, StoreError> {
    let prune_at = Expr::col(C::CapturedAt).add(prune * DAY);
    let archive_at = Expr::col(C::ActiveSince).add(archive * DAY);
    let mut select = Entity::find()
        .select_only()
        .column(C::Id)
        .filter(C::Id.gt(after_id))
        .filter(
            Condition::any()
                .add(Expr::col(C::PruneAt).gt(prune_at.clone()))
                .add(Expr::col(C::ArchiveAt).gt(archive_at.clone()))
                .add(C::ArchiveDays.gt(archive)),
        );
    if let Some(alias) = model {
        select = select.filter(C::Model.eq(alias));
    }
    let ids: Vec<i64> = select
        .order_by_asc(C::Id)
        .limit(TIGHTEN_BATCH)
        .into_tuple()
        .all(tx)
        .await?;
    let Some(&last_id) = ids.last() else {
        return Ok(None);
    };
    let minimum = |left: Expr, right: Expr| Expr::from(Func::cust("min").arg(left).arg(right));
    let new_prune = minimum(Expr::col(C::PruneAt), prune_at);
    let new_archive = minimum(
        minimum(Expr::col(C::ArchiveAt), archive_at),
        new_prune.clone(),
    );
    Entity::update_many()
        .filter(C::Id.is_in(ids.iter().copied()))
        .col_expr(C::PruneAt, new_prune)
        .col_expr(C::ArchiveAt, new_archive)
        .col_expr(
            C::ArchiveDays,
            minimum(Expr::col(C::ArchiveDays), Expr::value(archive)),
        )
        .exec(tx)
        .await?;
    if (ids.len() as u64) < TIGHTEN_BATCH {
        Ok(None)
    } else {
        Ok(Some(last_id))
    }
}

/// Bound existing deadlines in the same transaction as the settings write, in bounded batches.
pub async fn tighten_in(
    tx: &DatabaseTransaction,
    model: Option<&str>,
    archive: u16,
    prune: u16,
) -> Result<(), StoreError> {
    let archive = i64::from(std::cmp::min(archive, prune));
    let prune = i64::from(prune);
    let mut after_id = 0;
    while let Some(next) = tighten_batch(tx, model, archive, prune, after_id).await? {
        after_id = next;
    }
    Ok(())
}

/// Tighten capture deadlines in separate batched transactions to keep write locks short.
pub async fn tighten(
    store: &RecordStore,
    model: Option<&str>,
    archive: u16,
    prune: u16,
) -> Result<(), StoreError> {
    let archive = i64::from(std::cmp::min(archive, prune));
    let prune = i64::from(prune);
    let mut after_id = 0;
    loop {
        let tx = store.begin_write().await?;
        let next = tighten_batch(&tx, model, archive, prune, after_id).await?;
        tx.commit().await?;
        match next {
            Some(id) => after_id = id,
            None => return Ok(()),
        }
    }
}
