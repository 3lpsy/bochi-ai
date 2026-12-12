use axum::{
    Json,
    extract::{Path, Query, State},
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_request_logs as logs;
use bochi_ai_wire_meta::is_valid_id;
use bochi_ai_wire_request_captures::{
    CaptureBodySide, RequestCaptureBodyData, RequestCaptureBodyPageParams, RequestCaptureDetailData,
};

pub async fn detail(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<RequestCaptureDetailData>, Error> {
    authorize_disclosure(&store, &id, "inspect").await?;
    logs::detail(&store, &id)
        .await?
        .map(Json)
        .ok_or_else(Error::missing)
}

pub async fn restore(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<RequestCaptureDetailData>, Error> {
    authorize_disclosure(&store, &id, "restore").await?;
    logs::restore(&store, &id)
        .await?
        .map(Json)
        .ok_or_else(Error::missing)
}

pub async fn body_page(
    State(store): State<RecordStore>,
    Path((id, side)): Path<(String, CaptureBodySide)>,
    Query(params): Query<RequestCaptureBodyPageParams>,
) -> Result<Json<RequestCaptureBodyData>, Error> {
    authorize_disclosure(&store, &id, "inspect").await?;
    logs::body_page(&store, &id, side, params.offset)
        .await
        .map_err(|error| match error {
            bochi_ai_record_store::StoreError::Invalid => Error::bad("invalid capture offset"),
            other => other.into(),
        })?
        .map(Json)
        .ok_or_else(Error::missing)
}

// The admin middleware supplies the actor. Require a durable access record before returning bodies.
async fn authorize_disclosure(store: &RecordStore, id: &str, event: &str) -> Result<(), Error> {
    if !is_valid_id(id) {
        return Err(Error::bad("invalid capture identifier"));
    }
    bochi_ai_admin_audit::record_capture_access(store.db(), id, event)
        .await
        .map_err(|_| Error::database())
}
