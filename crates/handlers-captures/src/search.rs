use axum::{Json, extract::State};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_request_logs as logs;
use bochi_ai_wire_request_captures::{
    RequestCaptureListData, RequestCaptureSearchData, RequestCaptureStorageData,
};

pub async fn latest(
    State(store): State<RecordStore>,
) -> Result<Json<RequestCaptureListData>, Error> {
    list(&store, RequestCaptureSearchData::default()).await
}

pub async fn search(
    State(store): State<RecordStore>,
    Json(params): Json<RequestCaptureSearchData>,
) -> Result<Json<RequestCaptureListData>, Error> {
    list(&store, params).await
}

async fn list(
    store: &RecordStore,
    params: RequestCaptureSearchData,
) -> Result<Json<RequestCaptureListData>, Error> {
    if !params.is_valid() {
        return Err(Error::bad("invalid capture filters or pagination"));
    }
    logs::list(store, &params)
        .await
        .map(Json)
        .map_err(Error::from)
}

pub async fn stats(
    State(store): State<RecordStore>,
) -> Result<Json<RequestCaptureStorageData>, Error> {
    logs::stats(&store).await.map(Json).map_err(Error::from)
}
