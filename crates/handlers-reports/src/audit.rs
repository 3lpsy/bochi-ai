use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_audit::{AuditEventListData, AuditEventListParams};

pub async fn audit(
    State(store): State<RecordStore>,
    Query(params): Query<AuditEventListParams>,
) -> Result<Json<AuditEventListData>, Error> {
    if !params.is_valid() {
        return Err(Error::bad(
            "use a positive cursor, a limit between 1 and 100 and known filters",
        ));
    }
    bochi_ai_queries::audit_events(store.db(), &params)
        .await
        .map(Json)
        .map_err(|_| Error::database())
}
