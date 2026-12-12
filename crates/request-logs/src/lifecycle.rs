use crate::{
    capture::DAY,
    chunks::{self, Stage},
    codec::{self, CHUNK, Lane, Worker},
    content, summary,
};
use bochi_ai_orm::request_capture::{Column as C, Entity, Model};
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::{
    CaptureBodySide, RequestCaptureBodyData, RequestCaptureContentData, RequestCaptureDetailData,
};
use chrono::Utc;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, TransactionTrait, sea_query::Expr,
};

fn now() -> i64 {
    Utc::now().timestamp_millis()
}
async fn live(db: &impl ConnectionTrait, id: &str) -> Result<Option<Model>, StoreError> {
    if !bochi_ai_wire_meta::is_valid_id(id) {
        return Err(StoreError::Invalid);
    }
    Ok(Entity::find()
        .filter(C::RequestId.eq(id))
        .filter(C::PruneAt.gt(now()))
        .one(db)
        .await?)
}

async fn is_disclosable(store: &RecordStore, row: &Model) -> Result<bool, StoreError> {
    let time = now();
    Ok(Entity::find_by_id(row.id)
        .filter(C::Generation.eq(&row.generation))
        .filter(C::Archived.eq(false))
        .filter(C::PruneAt.gt(time))
        .filter(C::ArchiveAt.gt(time))
        .one(store.db())
        .await?
        .is_some())
}

pub async fn detail(
    store: &RecordStore,
    id: &str,
) -> Result<Option<RequestCaptureDetailData>, StoreError> {
    let worker = Lane::Admin.enter().await?;
    for _ in 0..3 {
        let tx = store.db().begin().await?;
        let Some(row) = live(&tx, id).await? else {
            return Ok(None);
        };
        if row.archived {
            return Ok(Some(RequestCaptureDetailData {
                summary: summary::wire(row)?,
                content: None,
            }));
        }
        if row.archive_at <= now() {
            tx.commit().await?;
            change(store, &worker, &row, true).await?;
            continue;
        }
        let raw_request = content::fetch_page(&tx, &row, CaptureBodySide::Request, 0).await?;
        let raw_response = content::fetch_page(&tx, &row, CaptureBodySide::Response, 0).await?;
        tx.commit().await?;
        let content = RequestCaptureContentData {
            request: content::decode_page(store, &worker, &row, raw_request).await?,
            response: content::decode_page(store, &worker, &row, raw_response).await?,
        };
        if row.prune_at <= now() {
            return Ok(None);
        }
        if row.archive_at <= now() || !is_disclosable(store, &row).await? {
            continue;
        }
        return Ok(Some(RequestCaptureDetailData {
            summary: summary::wire(row)?,
            content: Some(content),
        }));
    }
    Err(StoreError::Conflict)
}

pub async fn body_page(
    store: &RecordStore,
    id: &str,
    side: CaptureBodySide,
    offset: u64,
) -> Result<Option<RequestCaptureBodyData>, StoreError> {
    let worker = Lane::Admin.enter().await?;
    let tx = store.db().begin().await?;
    let Some(row) = live(&tx, id).await? else {
        return Ok(None);
    };
    if row.archived || row.archive_at <= now() {
        return Ok(None);
    }
    let raw = content::fetch_page(&tx, &row, side, offset).await?;
    tx.commit().await?;
    let page = content::decode_page(store, &worker, &row, raw).await?;
    Ok(is_disclosable(store, &row).await?.then_some(page))
}

pub async fn restore(
    store: &RecordStore,
    id: &str,
) -> Result<Option<RequestCaptureDetailData>, StoreError> {
    {
        let worker = Lane::Admin.enter().await?;
        for _ in 0..3 {
            let Some(row) = live(store.db(), id).await? else {
                return Ok(None);
            };
            if row.archived {
                change(store, &worker, &row, false).await?;
            } else if row.archive_at <= now() {
                let start = now();
                Entity::update_many()
                    .filter(C::Id.eq(row.id))
                    .filter(C::Generation.eq(&row.generation))
                    .filter(C::ArchiveAt.eq(row.archive_at))
                    .filter(C::PruneAt.eq(row.prune_at))
                    .filter(C::PruneAt.gt(start))
                    .col_expr(C::ActiveSince, Expr::value(start))
                    .col_expr(
                        C::ArchiveAt,
                        Expr::value((start + i64::from(row.archive_days) * DAY).min(row.prune_at)),
                    )
                    .exec(store.db())
                    .await?;
            } else {
                break;
            }
        }
    }
    detail(store, id).await
}

pub(super) async fn change(
    store: &RecordStore,
    worker: &Worker,
    row: &Model,
    archive: bool,
) -> Result<(), StoreError> {
    let mut stage = Stage::new(store, codec::row_owner(row), archive).await?;
    let result = replace(store, worker, row, &mut stage).await;
    if !matches!(result, Ok(true)) {
        chunks::discard(store.db(), &stage.key.generation).await?;
        // A concurrent prune or a completed conversion can remove the old generation between chunk reads.
        if Entity::find_by_id(row.id)
            .filter(C::Generation.eq(&row.generation))
            .one(store.db())
            .await?
            .is_none()
        {
            return Ok(());
        }
    }
    result.map(|_| ())
}

async fn replace(
    store: &RecordStore,
    worker: &Worker,
    row: &Model,
    stage: &mut Stage,
) -> Result<bool, StoreError> {
    for side in [CaptureBodySide::Request, CaptureBodySide::Response] {
        let parts = chunks::length(row, side)?.div_ceil(CHUNK as u64);
        for part in 0..parts as i64 {
            let bytes = chunks::read(store, worker, row, side, part).await?;
            let key = stage.key.clone();
            let keys = store.clone();
            let blob = codec::blocking(worker, move || key.seal(&keys, side, part, bytes)).await?;
            stage.insert(store, side, part, blob).await?;
        }
    }
    let tx = store.begin_write().await?;
    stage.flush_in(&tx).await?;
    let start = now();
    let mut update = Entity::update_many()
        .filter(C::Id.eq(row.id))
        .filter(C::Generation.eq(&row.generation))
        .filter(C::ArchiveAt.eq(row.archive_at))
        .filter(C::PruneAt.eq(row.prune_at))
        .filter(C::PruneAt.gt(start))
        .col_expr(C::Generation, Expr::value(stage.key.generation.clone()))
        .col_expr(C::Archived, Expr::value(stage.key.archived))
        .col_expr(C::StoredBytes, Expr::value(stage.bytes));
    if !stage.key.archived {
        update = update
            .col_expr(C::ActiveSince, Expr::value(start))
            .col_expr(
                C::ArchiveAt,
                Expr::value((start + i64::from(row.archive_days) * DAY).min(row.prune_at)),
            );
    }
    let changed = update.exec(&tx).await?.rows_affected == 1;
    if changed {
        chunks::discard(&tx, &row.generation).await?;
    }
    tx.commit().await?;
    Ok(changed)
}
