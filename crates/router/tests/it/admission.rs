use super::{
    model_gateway::{ADMIN, ok, send},
    upstream::Upstream,
};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::json;
use std::sync::atomic::Ordering;

#[tokio::test]
async fn admission_accounts_for_all_outputs_and_records_the_client_status() {
    let upstream = Upstream::serve().await;
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("data.sqlite"), &[93; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    // The fixture's private CA is untrusted so a valid request fails before the upstream sees it.
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store.clone(),
        access,
        gateway,
        dir.path().to_owned(),
        None,
        Default::default(),
    );
    ok(
        &app,
        "POST",
        "/api/admin/records/providers",
        ADMIN,
        json!({
            "id":"up","data":{"kind":"compatible","base_url":upstream.address,"metered":true}
        }),
    )
    .await;
    ok(
        &app,
        "POST",
        "/api/admin/records/models",
        ADMIN,
        json!({
            "id":"demo","data":{"target":"provider:up","upstream_model":"actual-model",
            "max_output_tokens":10,"output_micros_per_million":1000000,"enabled":true}
        }),
    )
    .await;
    ok(
        &app,
        "POST",
        "/team/new",
        ADMIN,
        json!({
            "team_id":"lab","models":["demo"],"max_budget":0.000025
        }),
    )
    .await;
    ok(
        &app,
        "POST",
        "/api/admin/records/policies",
        ADMIN,
        json!({
            "id":"lab","data":{"guard_credentials":true}
        }),
    )
    .await;
    let issued = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"lab","models":["demo"]}),
    )
    .await;
    let key = issued["key"].as_str().unwrap();
    let gemini = "/v1beta/models/demo:generateContent";
    let chat = "/v1/chat/completions";
    for (path, body, status, outcome) in [
        (
            gemini,
            json!({"generation_config":{"max_output_tokens":11}}),
            StatusCode::BAD_REQUEST,
            "Request rejected",
        ),
        (
            gemini,
            json!({"generationConfig":{"candidateCount":3}}),
            StatusCode::TOO_MANY_REQUESTS,
            "Reservation denied",
        ),
        (
            "/v1/completions",
            json!({"model":"demo","prompt":["a","b"],"best_of":2,"max_tokens":8}),
            StatusCode::TOO_MANY_REQUESTS,
            "Reservation denied",
        ),
        (
            chat,
            json!({"model":"demo","max_tokens":1,"max_completion_tokens":11}),
            StatusCode::BAD_REQUEST,
            "Request rejected",
        ),
        (
            chat,
            json!({"model":"demo","messages":[{"role":"user","content":"Bearer sk-test-fixture"}]}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "Input denied",
        ),
        (
            "/v1/completions",
            json!({"model":"demo","prompt":[1,2],"best_of":2,"max_tokens":8}),
            StatusCode::BAD_GATEWAY,
            "Upstream connection failed",
        ),
    ] {
        let count = store.list("requests").await.unwrap().len();
        let (actual, message) = send(&app, "POST", path, key, body).await;
        assert_eq!(actual, status, "{path}: {message}");
        let records = store.list("requests").await.unwrap();
        assert_eq!(records.len(), count + 1);
        assert!(
            records.iter().any(|row| row.data["path"] == path
                && row.data["status"] == status.as_u16()
                && row.data["outcome"] == outcome
                && row.data["spend_micros"] == 0
                && row.data["estimated_charge"] == false),
            "{path}: {outcome}"
        );
    }
    assert_eq!(upstream.count.load(Ordering::SeqCst), 0);
}
