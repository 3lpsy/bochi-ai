use crate::{capture::DAY, chunks, codec::Lane, lifecycle};
use bochi_ai_orm::request_capture::{Column as C, Entity};
use bochi_ai_record_store::{RecordStore, StoreError};
use chrono::Utc;
use sea_orm::{
    ColumnTrait, EntityTrait, ExprTrait, QueryFilter, QueryOrder, QuerySelect, sea_query::Expr,
};

pub async fn maintain(store: &RecordStore) -> Result<(), StoreError> {
    let cutoff = Utc::now().timestamp_millis();
    loop {
        let tx = store.begin_write().await?;
        let due: Vec<(i64, String)> = Entity::find()
            .select_only()
            .column(C::Id)
            .column(C::Generation)
            .filter(C::PruneAt.lte(cutoff))
            .order_by_asc(C::PruneAt)
            .limit(16)
            .into_tuple()
            .all(&tx)
            .await?;
        for (id, generation) in &due {
            Entity::delete_by_id(*id).exec(&tx).await?;
            chunks::discard(&tx, generation).await?;
        }
        tx.commit().await?;
        if due.len() < 16 {
            break;
        }
    }
    chunks::abandoned(store, cutoff - DAY).await?;
    let mut cursor: Option<(i64, i64)> = None;
    let mut failed = false;
    loop {
        let mut query = Entity::find()
            .filter(C::Archived.eq(false))
            .filter(C::ArchiveAt.lte(cutoff));
        if let Some((archive_at, id)) = cursor {
            query = query.filter(
                Expr::tuple([Expr::col(C::ArchiveAt), Expr::col(C::Id)])
                    .gt(Expr::tuple([Expr::val(archive_at), Expr::val(id)])),
            );
        }
        let rows = query
            .order_by_asc(C::ArchiveAt)
            .order_by_asc(C::Id)
            .limit(64)
            .all(store.db())
            .await?;
        if rows.is_empty() {
            break;
        }
        for row in rows {
            let next = (row.archive_at, row.id);
            let worker = Lane::Maintenance.enter().await?;
            failed |= lifecycle::change(store, &worker, &row, true).await.is_err();
            cursor = Some(next);
        }
    }
    if failed {
        Err(StoreError::Database)
    } else {
        Ok(())
    }
}
