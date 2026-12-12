use crate::{CaptureContent, CaptureMeta, CapturePolicy, codec::CHUNK, save, search};
use bochi_ai_orm::request_capture::{Column as C, Entity};
use bochi_ai_record_store::RecordStore;
use chrono::Utc;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use std::io::Cursor;

#[tokio::test]
async fn search_budget_stops_scanning_before_reading_past_limit() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("test.sqlite"), &[3u8; 32])
        .await
        .unwrap();
    let now = Utc::now().timestamp_millis();
    let body = format!("{}needle", "a".repeat(CHUNK + 32));
    save(
        &store,
        CapturePolicy {
            captured_at: now,
            archive_days: 7,
            prune_days: 30,
        },
        CaptureMeta {
            request_id: "req-budget",
            team: "team",
            key: "key",
            user_id: None,
            model: "model",
            path: "/v1/responses",
            session_id: None,
            status: 200,
        },
        CaptureContent {
            request: Box::new(Cursor::new(body.into_bytes())),
            response: Box::new(Cursor::new(Vec::new())),
            request_truncated: false,
            response_truncated: false,
            request_note: None,
            response_note: None,
        },
    )
    .await
    .unwrap();
    let row = Entity::find()
        .filter(C::RequestId.eq("req-budget"))
        .one(store.db())
        .await
        .unwrap()
        .unwrap();
    let pattern = search::Pattern::new("needle").unwrap();
    let (found_capped, scanned_capped) = search::matches(&store, row.id, &pattern, CHUNK as u64)
        .await
        .unwrap();
    assert!(!found_capped);
    assert_eq!(scanned_capped, CHUNK as u64);

    let (found_full, scanned_full) = search::matches(&store, row.id, &pattern, (CHUNK * 2) as u64)
        .await
        .unwrap();
    assert!(found_full);
    assert!(scanned_full > CHUNK as u64);
}
