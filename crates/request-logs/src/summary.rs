use bochi_ai_orm::request_capture as row;
use bochi_ai_record_store::StoreError;
use bochi_ai_wire_request_captures::RequestCaptureSummaryData;
use chrono::DateTime;

pub(super) fn wire(row: row::Model) -> Result<RequestCaptureSummaryData, StoreError> {
    let time = |stamp| DateTime::from_timestamp_millis(stamp).ok_or(StoreError::Invalid);
    Ok(RequestCaptureSummaryData {
        request_id: row.request_id,
        team: row.team,
        key: row.key,
        user_id: row.user_id,
        model: row.model,
        path: row.path,
        session_id: row.session_id,
        conversation_id: row.conversation_id,
        status: row.status.try_into().map_err(|_| StoreError::Invalid)?,
        captured_at: time(row.captured_at)?,
        archive_at: time(row.archive_at)?,
        prune_at: time(row.prune_at)?,
        archived: row.archived,
        stored_bytes: row
            .stored_bytes
            .try_into()
            .map_err(|_| StoreError::Invalid)?,
    })
}
