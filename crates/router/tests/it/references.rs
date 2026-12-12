use super::model_gateway::{ADMIN, ok, send};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};

async fn app(dir: &tempfile::TempDir) -> axum::Router {
    let store = RecordStore::connect(&dir.path().join("records"), &[8; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    bochi_ai_router::router(
        store,
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    )
}

async fn create(app: &axum::Router, kind: &str, id: &str, data: Value) -> Value {
    let path = format!("/api/admin/records/{kind}");
    ok(app, "POST", &path, ADMIN, json!({"id":id,"data":data})).await
}

fn error(body: &str) -> Value {
    serde_json::from_str::<Value>(body).unwrap()["error"].clone()
}

#[tokio::test]
async fn a_model_cannot_target_a_subscription_provider_directly() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(&dir).await;
    create(&app, "providers", "claude", json!({"kind":"claude"})).await;
    let model = json!({"id":"sonnet","data":{"target":"provider:claude","upstream_model":"claude-sonnet-4-5","max_output_tokens":64,"enabled":true}});
    let (status, body) = send(&app, "POST", "/api/admin/records/models", ADMIN, model).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error(&body)["message"]
            .as_str()
            .unwrap()
            .contains("through a pool")
    );
}

#[tokio::test]
async fn a_blocked_delete_names_the_pools_and_models_that_hold_it() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(&dir).await;
    let provider = create(&app, "providers", "codex", json!({"kind":"codex"})).await;
    let account = create(
        &app,
        "subscriptions",
        "work",
        json!({"provider":"codex","plan":"pro"}),
    )
    .await;
    create(
        &app,
        "pools",
        "codex-pro",
        json!({"provider":"codex","plan":"pro","members":[{"account":"work"}]}),
    )
    .await;
    create(&app, "models", "gpt", json!({"target":"pool:codex-pro","upstream_model":"gpt-5","max_output_tokens":64,"enabled":true})).await;

    let path = format!(
        "/api/admin/records/subscriptions/work?version={}",
        account["version"]
    );
    let (status, body) = send(&app, "DELETE", &path, ADMIN, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error(&body)["blocked_by"], json!(["pool codex-pro"]));

    let pool_row = ok(
        &app,
        "GET",
        "/api/admin/records/pools/codex-pro",
        ADMIN,
        Value::Null,
    )
    .await;
    let path = format!(
        "/api/admin/records/pools/codex-pro?version={}",
        pool_row["version"]
    );
    let (status, body) = send(&app, "DELETE", &path, ADMIN, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error(&body)["blocked_by"], json!(["model gpt"]));

    let path = format!(
        "/api/admin/records/providers/codex?version={}",
        provider["version"]
    );
    let (_, body) = send(&app, "DELETE", &path, ADMIN, Value::Null).await;
    assert_eq!(
        error(&body)["blocked_by"],
        json!(["account work", "pool codex-pro"])
    );
}
