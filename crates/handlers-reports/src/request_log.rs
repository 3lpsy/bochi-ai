use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_usage::{RequestLogListData, RequestLogListParams};

pub async fn request_logs(
    State(store): State<RecordStore>,
    Query(params): Query<RequestLogListParams>,
) -> Result<Json<RequestLogListData>, Error> {
    if !params.is_valid() {
        return Err(Error::bad("invalid request log filters or pagination"));
    }
    bochi_ai_queries::request_logs(store.db(), &params)
        .await
        .map(Json)
        .map_err(|_| Error::database())
}
