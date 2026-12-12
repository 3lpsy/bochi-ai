use super::DirectoryResource;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use bochi_ai_access::{AccessError, validate_id};
use bochi_ai_queries::{DirectoryFilter, directory};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::native::{DirectoryPageData, DirectoryPageParams};
use bochi_ai_wire_meta::RecordData;

pub(super) fn decode<T: DirectoryResource>(row: RecordData) -> Result<RecordData<T>, AccessError> {
    Ok(RecordData {
        id: row.id,
        incarnation: row.incarnation,
        version: row.version,
        data: T::read(row.data)?,
    })
}
pub async fn list<T: DirectoryResource>(
    State(store): State<RecordStore>,
    Query(params): Query<DirectoryPageParams>,
) -> Result<Json<DirectoryPageData<T>>, AccessError> {
    page(&store, &params).await.map(Json)
}
/// One filtered page of a directory, decoded; the shared body of every directory list.
pub(super) async fn page<T: DirectoryResource>(
    store: &RecordStore,
    params: &DirectoryPageParams,
) -> Result<DirectoryPageData<T>, AccessError> {
    if !params.is_valid() {
        return Err(AccessError::Invalid("directory parameters"));
    }
    for id in [&params.team_id, &params.budget_id].into_iter().flatten() {
        validate_id(id)?;
    }
    let result = directory(
        store.db(),
        T::RESOURCE,
        DirectoryFilter {
            search: Some(params.search.trim()),
            team_id: params.team_id.as_deref(),
            budget_id: params.budget_id.as_deref(),
            active: params.active,
            ..Default::default()
        },
        params.page,
        params.page_size,
    )
    .await?;
    let items = result
        .records
        .into_iter()
        .map(decode::<T>)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(DirectoryPageData {
        items,
        total: result.total,
        page: params.page,
        page_size: params.page_size,
    })
}
pub async fn get<T: DirectoryResource>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<RecordData<T>>, AccessError> {
    record(&store, &id).await.map(Json)
}
pub(super) async fn record<T: DirectoryResource>(
    store: &RecordStore,
    id: &str,
) -> Result<RecordData<T>, AccessError> {
    validate_id(id)?;
    let row = store
        .get(T::RESOURCE.collection(), id)
        .await?
        .ok_or(AccessError::Missing)?;
    decode(row)
}
