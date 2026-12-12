use bochi_ai_record_store::RecordStore;
use bochi_ai_request_logs::{CaptureContent, CaptureMeta, policy, save};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::json;

pub fn model() -> ModelDeploymentConfigData {
    serde_json::from_value(json!({"target":"provider:lab","upstream_model":"model","max_output_tokens":64,"enabled":true})).unwrap()
}

pub async fn database() -> (tempfile::TempDir, RecordStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("logs.db"), &[17; 32])
        .await
        .unwrap();
    (dir, store)
}

pub async fn enable(store: &RecordStore) {
    store
        .put(
            "settings",
            "gateway",
            json!({
                "full_request_logging":true,
                "full_request_archive_days":7,
                "full_request_prune_days":12
            }),
            None,
        )
        .await
        .unwrap();
}

pub async fn capture(store: &RecordStore, id: &str, team: &str, key: &str, text: &str) {
    let mut model = model();
    model.full_request_archive_days = Some(2);
    let policy = policy(store, &model).await.unwrap().unwrap();
    save(
        store,
        policy,
        CaptureMeta {
            request_id: id,
            team,
            key,
            model: "assistant",
            status: 200,
            path: "/v1/chat/completions",
            session_id: Some("thread"),
            user_id: Some("reader"),
        },
        CaptureContent {
            request: Box::new(std::io::Cursor::new(text.as_bytes().to_vec())),
            response: Box::new(std::io::Cursor::new(vec![255, 254])),
            request_note: None,
            response_note: Some("Partial response".into()),
            request_truncated: false,
            response_truncated: true,
        },
    )
    .await
    .unwrap();
}
