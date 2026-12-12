use super::{EditableDirectory, resource::stored_fields, rows::decode};
use crate::lifecycle::{Save, archive_in, save};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use bochi_ai_access::AccessError;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{RecordData, RecordDeleteParams, RecordStoreData, RecordUpdateData};

pub async fn create<T: EditableDirectory>(
    State(store): State<RecordStore>,
    Json(body): Json<RecordStoreData<T::Store>>,
) -> Result<(StatusCode, Json<RecordData<T>>), AccessError> {
    let fields = stored_fields::<T>(body.data)?;
    let row = save(&store, T::RESOURCE, &body.id, &fields, Save::New, true).await?;
    Ok((StatusCode::CREATED, Json(decode(row)?)))
}
pub async fn update<T: EditableDirectory>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Json(body): Json<RecordUpdateData<T::Edit>>,
) -> Result<Json<RecordData<T>>, AccessError> {
    if body.version < 1 {
        return Err(AccessError::Invalid("version"));
    }
    let fields = stored_fields::<T>(body.data)?;
    let row = save(
        &store,
        T::RESOURCE,
        &id,
        &fields,
        Save::Existing(Some(body.version)),
        true,
    )
    .await?;
    Ok(Json(decode(row)?))
}
pub async fn remove<T: EditableDirectory>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Query(params): Query<RecordDeleteParams>,
) -> Result<StatusCode, AccessError> {
    if params.version < 1 {
        return Err(AccessError::Invalid("version"));
    }
    let tx = store.begin_write().await?;
    archive_in(&store, &tx, T::RESOURCE, &id, Some(params.version)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
