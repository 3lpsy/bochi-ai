use crate::{search, summary};
use bochi_ai_orm::request_capture::{Column as C, Entity, Model};
use bochi_ai_orm::{capture_chunk as chunk, capture_generation as generation};
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::{
    RequestCaptureCursorData, RequestCaptureListData, RequestCaptureSearchData,
    RequestCaptureStorageData,
};
use chrono::Utc;
use sea_orm::{
    ColumnTrait, EntityTrait, ExprTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait,
    TransactionTrait,
    sea_query::{Expr, Func},
};

const SEARCH_ROWS: u64 = 64;
const SEARCH_BYTES: u64 = 32 * 1024 * 1024;

pub async fn list(
    store: &RecordStore,
    params: &RequestCaptureSearchData,
) -> Result<RequestCaptureListData, StoreError> {
    if !params.is_valid() {
        return Err(StoreError::Invalid);
    }
    let mut query = Entity::find().filter(C::PruneAt.gt(Utc::now().timestamp_millis()));
    for (column, value) in [
        (C::Team, &params.team),
        (C::Key, &params.key),
        (C::UserId, &params.user_id),
        (C::Model, &params.model),
        (C::SessionId, &params.session_id),
        (C::ConversationId, &params.conversation_id),
        (C::RequestId, &params.request_id),
    ] {
        if let Some(value) = value {
            query = query.filter(column.eq(value.as_str()));
        }
    }
    if let Some(before) = params.before {
        query = query.filter(
            Expr::tuple([Expr::col(C::CapturedAt), Expr::col(C::Id)]).lt(Expr::tuple([
                Expr::val(before.captured_at),
                Expr::val(before.id),
            ])),
        );
    }
    if let Some(archived) = params.archived {
        query = query.filter(C::Archived.eq(archived));
    }
    let needle = (!params.search.is_empty())
        .then(|| search::Pattern::new(&params.search))
        .transpose()?;
    let limit = u64::from(params.limit);
    let scan = if needle.is_none() { limit } else { SEARCH_ROWS };
    let mut candidates = query
        .order_by_desc(C::CapturedAt)
        .order_by_desc(C::Id)
        .limit(scan + 1)
        .all(store.db())
        .await?
        .into_iter()
        .peekable();
    let mut result = RequestCaptureListData {
        items: Vec::new(),
        next: None,
    };
    let mut read = 0;
    let mut count = 0;
    while let Some(row) = candidates.next() {
        // Read one encrypted body at a time. The cursor can advance past a page with no matches.
        let cursor = RequestCaptureCursorData {
            captured_at: row.captured_at,
            id: row.id,
        };
        let matches = match needle.as_ref() {
            Some(needle) if !metadata_matches(&row, needle) => {
                let remaining = SEARCH_BYTES.saturating_sub(read);
                let (matched, size) = search::matches(store, row.id, needle, remaining).await?;
                read += size;
                matched
            }
            _ => true,
        };
        if matches && row.prune_at > Utc::now().timestamp_millis() {
            result.items.push(summary::wire(row)?);
        }
        count += 1;
        if result.items.len() >= usize::from(params.limit) || read >= SEARCH_BYTES || count >= scan
        {
            result.next = candidates.peek().map(|_| cursor);
            break;
        }
    }
    Ok(result)
}

fn metadata_matches(row: &Model, needle: &search::Pattern) -> bool {
    [
        Some(&row.request_id),
        Some(&row.team),
        Some(&row.key),
        Some(&row.model),
        Some(&row.path),
        row.user_id.as_ref(),
        row.session_id.as_ref(),
    ]
    .into_iter()
    .flatten()
    .any(|v| needle.matches(v))
}

pub async fn stats(store: &RecordStore) -> Result<RequestCaptureStorageData, StoreError> {
    let tx = store.db().begin().await?;
    let totals: Vec<(bool, i64, i64)> = Entity::find()
        .select_only()
        .column(C::Archived)
        .column_as(C::Id.count(), "count")
        .column_as(C::StoredBytes.sum(), "bytes")
        .group_by(C::Archived)
        .into_tuple()
        .all(&tx)
        .await?;
    let mut result = RequestCaptureStorageData::default();
    for (archived, count, bytes) in totals {
        let count = u64::try_from(count).map_err(|_| StoreError::Invalid)?;
        let bytes = u64::try_from(bytes).map_err(|_| StoreError::Invalid)?;
        if archived {
            result.archived_count = count;
            result.archived_bytes = bytes;
        } else {
            result.current_count = count;
            result.current_bytes = bytes;
        }
    }
    let published = Entity::find()
        .select_only()
        .column(C::Generation)
        .into_query();
    let pending = generation::Entity::find()
        .select_only()
        .column(generation::Column::Id)
        .filter(generation::Column::Id.not_in_subquery(published))
        .into_query();
    let sum: Option<Option<i64>> = chunk::Entity::find()
        .select_only()
        .column_as(
            Expr::from(Func::sum(
                Func::cust("length").arg(Expr::col(chunk::Column::Payload)),
            )),
            "bytes",
        )
        .filter(chunk::Column::Generation.in_subquery(pending))
        .into_tuple()
        .one(&tx)
        .await?;
    result.staging_bytes =
        u64::try_from(sum.flatten().unwrap_or(0)).map_err(|_| StoreError::Invalid)?;
    tx.commit().await?;
    Ok(result)
}
