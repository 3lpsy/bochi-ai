use super::model_gateway::{ADMIN, ok, send};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::json;

#[tokio::test]
async fn exhausted_subscriptions_explain_skips_in_operator_log_only() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("gateway.db"), &[4; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store.clone(),
        access,
        gateway,
        dir.path().to_owned(),
        None,
        Default::default(),
    );
    for (kind, id, data) in [
        ("providers", "enterprise", json!({"kind":"codex"})),
        (
            "subscriptions",
            "missing-login",
            json!({"provider":"enterprise","plan":"pro"}),
        ),
        (
            "pools",
            "members",
            json!({"provider":"enterprise","plan":"pro","members":[{"account":"missing-login"}]}),
        ),
        (
            "models",
            "assistance",
            json!({"target":"pool:members","upstream_model":"gpt","max_output_tokens":100,"enabled":true}),
        ),
    ] {
        ok(
            &app,
            "POST",
            &format!("/api/admin/records/{kind}"),
            ADMIN,
            json!({"id":id,"data":data}),
        )
        .await;
    }
    let key = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"models":["assistance"]}),
    )
    .await;
    let (status, body) = send(
        &app,
        "POST",
        "/v1/responses",
        key["key"].as_str().unwrap(),
        json!({"model":"assistance","input":"private prompt"}),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(!body.contains("missing-login"));
    let rows = store.list("requests").await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].data["status"], 503);
    assert_eq!(
        rows[0].data["decisions"],
        json!(["missing-login: sign-in required"])
    );
    assert!(!rows[0].data.to_string().contains("private prompt"));
}
