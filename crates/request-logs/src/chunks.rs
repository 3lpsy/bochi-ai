use crate::codec::{self, BlobKey, CHUNK, Worker};
use bochi_ai_orm::{
    capture_chunk as chunk, capture_generation as generation, request_capture as row,
};
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::CaptureBodySide;
use chrono::Utc;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, QueryFilter, QuerySelect,
    QueryTrait, Set, sea_query::Expr,
};
use std::time::{Duration, Instant};

const CHUNK_BATCH: usize = 16;

pub(super) struct Stage {
    pub key: BlobKey,
    pub bytes: i64,
    heartbeat: Instant,
    pending: Vec<chunk::ActiveModel>,
}
impl Stage {
    pub async fn new(
        store: &RecordStore,
        owner: String,
        archived: bool,
    ) -> Result<Self, StoreError> {
        let name = uuid::Uuid::new_v4().to_string();
        generation::Entity::insert(generation::ActiveModel {
            id: Set(name.clone()),
            touched: Set(Utc::now().timestamp_millis()),
        })
        .exec_without_returning(store.db())
        .await?;
        Ok(Self {
            key: BlobKey {
                owner,
                generation: name,
                archived,
            },
            bytes: 0,
            heartbeat: Instant::now(),
            pending: Vec::with_capacity(CHUNK_BATCH),
        })
    }
    pub async fn insert(
        &mut self,
        store: &RecordStore,
        side: CaptureBodySide,
        part: i64,
        blob: Vec<u8>,
    ) -> Result<(), StoreError> {
        self.bytes = self
            .bytes
            .checked_add(blob.len() as i64)
            .ok_or(StoreError::Invalid)?;
        self.pending.push(chunk::ActiveModel {
            generation: Set(self.key.generation.clone()),
            side: Set(codec::side_id(side)),
            part: Set(part),
            payload: Set(blob),
        });
        if self.pending.len() >= CHUNK_BATCH {
            self.flush(store).await?;
        }
        Ok(())
    }
    /// Write buffered chunks in a single transaction so large bodies avoid per-chunk fsyncs.
    pub async fn flush(&mut self, store: &RecordStore) -> Result<(), StoreError> {
        if self.pending.is_empty() && self.heartbeat.elapsed() < Duration::from_secs(300) {
            return Ok(());
        }
        let tx = store.begin_write().await?;
        self.flush_in(&tx).await?;
        tx.commit().await?;
        Ok(())
    }
    /// Write any remaining buffered chunks inside the caller's publish or swap transaction.
    pub async fn flush_in(&mut self, tx: &DatabaseTransaction) -> Result<(), StoreError> {
        if self.heartbeat.elapsed() >= Duration::from_secs(300) {
            generation::Entity::update_many()
                .filter(generation::Column::Id.eq(&self.key.generation))
                .col_expr(
                    generation::Column::Touched,
                    Expr::value(Utc::now().timestamp_millis()),
                )
                .exec(tx)
                .await?;
            self.heartbeat = Instant::now();
        }
        if !self.pending.is_empty() {
            let batch = std::mem::take(&mut self.pending);
            chunk::Entity::insert_many(batch)
                .exec_without_returning(tx)
                .await?;
        }
        Ok(())
    }
}

pub(super) fn length(row: &row::Model, side: CaptureBodySide) -> Result<u64, StoreError> {
    u64::try_from(match side {
        CaptureBodySide::Request => row.request_bytes,
        CaptureBodySide::Response => row.response_bytes,
    })
    .map_err(|_| StoreError::Invalid)
}

pub(super) async fn fetch_raw(
    db: &impl ConnectionTrait,
    row: &row::Model,
    side: CaptureBodySide,
    part: i64,
) -> Result<(Vec<u8>, usize), StoreError> {
    let start = (part as u64)
        .checked_mul(CHUNK as u64)
        .ok_or(StoreError::Invalid)?;
    let expected = length(row, side)?
        .checked_sub(start)
        .ok_or(StoreError::Invalid)?
        .min(CHUNK as u64) as usize;
    if expected == 0 {
        return Ok((vec![], 0));
    }
    let stored = chunk::Entity::find_by_id((row.generation.clone(), codec::side_id(side), part))
        .one(db)
        .await?
        .ok_or(StoreError::Crypto)?;
    Ok((stored.payload, expected))
}

pub(super) async fn open_raw(
    store: &RecordStore,
    worker: &Worker,
    row: &row::Model,
    side: CaptureBodySide,
    part: i64,
    payload: Vec<u8>,
    expected: usize,
) -> Result<Vec<u8>, StoreError> {
    if expected == 0 {
        return Ok(vec![]);
    }
    let key = BlobKey {
        owner: codec::row_owner(row),
        generation: row.generation.clone(),
        archived: row.archived,
    };
    let store = store.clone();
    codec::blocking(worker, move || {
        key.open(&store, side, part, payload, expected)
    })
    .await
}

pub(super) async fn read(
    store: &RecordStore,
    worker: &Worker,
    row: &row::Model,
    side: CaptureBodySide,
    part: i64,
) -> Result<Vec<u8>, StoreError> {
    let (payload, expected) = fetch_raw(store.db(), row, side, part).await?;
    open_raw(store, worker, row, side, part, payload, expected).await
}

/// Delete only unpublished generations. A crash between staging chunks and publication leaves no browsable capture.
pub(super) async fn discard(
    db: &impl ConnectionTrait,
    generation_id: &str,
) -> Result<(), StoreError> {
    let live = row::Entity::find()
        .select_only()
        .column(row::Column::Generation)
        .into_query();
    generation::Entity::delete_by_id(generation_id)
        .filter(generation::Column::Id.not_in_subquery(live))
        .exec(db)
        .await?;
    Ok(())
}
pub(super) async fn abandoned(store: &RecordStore, cutoff: i64) -> Result<(), StoreError> {
    let live = row::Entity::find()
        .select_only()
        .column(row::Column::Generation)
        .into_query();
    generation::Entity::delete_many()
        .filter(generation::Column::Touched.lt(cutoff))
        .filter(generation::Column::Id.not_in_subquery(live))
        .exec(store.db())
        .await?;
    Ok(())
}
