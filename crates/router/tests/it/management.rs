use super::model_gateway::{ADMIN, ok, send};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};

#[tokio::test]
async fn management_clients_can_manage_the_entire_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("records"), &[8; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store.clone(),
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    );
    let sparse = json!({"kind":"codex"});
    let provider = ok(
        &app,
        "POST",
        "/api/admin/records/providers",
        ADMIN,
        json!({"id":"spare","data":sparse}),
    )
    .await;
    assert_eq!(provider["data"], sparse);
    let path = "/api/admin/records/providers/spare";
    assert_eq!(ok(&app, "GET", path, ADMIN, Value::Null).await, provider);
    let replacement = json!({"kind":"codex","enabled":false});
    let updated = ok(
        &app,
        "PUT",
        path,
        ADMIN,
        json!({"version":provider["version"],"data":replacement}),
    )
    .await;
    assert_eq!(updated["data"], replacement);
    assert_eq!(
        send(
            &app,
            "PUT",
            path,
            ADMIN,
            json!({"version":provider["version"],"data":sparse})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (status, error) = send(
        &app,
        "POST",
        "/api/admin/records/providers",
        ADMIN,
        json!({"id":"bad","data":{"kind":9}}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_str::<Value>(&error).unwrap()["error"]["message"],
        "invalid provider, subscription or pool configuration"
    );
    let alias = "tools";
    let provider = ok(&app, "POST", "/api/admin/records/providers", ADMIN, json!({
        "id":"openai", "data":{"kind":"compatible","base_url":"https://provider.example/v1","auth":"bearer","metered":false}
    })).await;
    ok(
        &app,
        "POST",
        "/api/admin/providers/openai/credential",
        ADMIN,
        json!({"token":"fixture-secret-only"}),
    )
    .await;
    let model = ok(
        &app,
        "POST",
        "/model/new",
        ADMIN,
        json!({
            "model_name":alias, "model_info":{"id":"deployment-one"},
            "litellm_params":{"model":"openai/org/model","input_cost_per_token":0.000001}
        }),
    )
    .await;
    assert_eq!(model["model_info"]["id"], "deployment-one");
    assert_eq!(model["litellm_params"]["model"], "openai/org/model");
    assert_eq!(
        ok(
            &app,
            "GET",
            "/api/admin/records/providers/openai",
            ADMIN,
            Value::Null
        )
        .await,
        provider
    );
    ok(&app, "POST", "/model/update", ADMIN, json!({"model_info":{"id":"deployment-one"},"litellm_params":{"max_tokens":128,"timeout":37}})).await;
    let model = store.get("models", alias).await.unwrap().unwrap().data;
    assert_eq!(model["timeout_seconds"], 37);
    assert_eq!(model["upstream_model"], "org/model");
    assert_eq!(model["input_micros_per_million"], 1_000_000);
    let records = ok(
        &app,
        "GET",
        "/api/admin/records/models?limit=1&offset=0",
        ADMIN,
        Value::Null,
    )
    .await;
    assert_eq!(records[0]["id"], alias);
    assert_eq!(
        ok(
            &app,
            "GET",
            "/api/admin/records/models?limit=1&offset=1",
            ADMIN,
            Value::Null
        )
        .await,
        json!([])
    );
    let (status, body) = send(
        &app,
        "GET",
        "/api/admin/records/models?limit=1001",
        ADMIN,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({"error":{"message":"limit must be 1 through 1000"}})
    );
    let budget = json!({"budget_id":"monthly","max_budget":10.0,"soft_budget":5.0});
    let team = json!({"team_id":"design","budget_id":"monthly","models":[alias]});
    let user = json!({"user_id":"operator-one"});
    let member = json!({"team_id":"design","member":{"user_id":"operator-one","role":"user"}});
    for (method, path, body) in [
        ("POST", "/budget/new", budget.clone()),
        ("POST", "/budget/update", budget.clone()),
        ("POST", "/budget/info", json!({"budgets":["monthly"]})),
        ("GET", "/budget/list?page=1&page_size=100", Value::Null),
        ("POST", "/team/new", team.clone()),
        ("POST", "/team/update", team.clone()),
        ("GET", "/team/list?page=1&page_size=100", Value::Null),
        ("POST", "/user/new", user.clone()),
        ("POST", "/user/update", user.clone()),
        ("GET", "/user/list?page=1&page_size=100", Value::Null),
        ("GET", "/user/info?user_id=operator-one", Value::Null),
        ("POST", "/team/member_add", member.clone()),
        (
            "POST",
            "/team/member_update",
            json!({"team_id":"design","member":{"user_id":"operator-one","role":"admin"}}),
        ),
        ("GET", "/team/info?team_id=design", Value::Null),
        ("POST", "/team/member_delete", member.clone()),
    ] {
        ok(&app, method, path, ADMIN, body).await;
    }
    let signed_in = store.get("users", "operator-one").await.unwrap().unwrap();
    let mut stamped = signed_in.data.clone();
    stamped["last_sign_in_at"] = json!("2026-12-05T09:30:00+00:00");
    store
        .put("users", "operator-one", stamped, Some(signed_in.version))
        .await
        .unwrap();
    let forged = json!({"user_id":"operator-one","last_sign_in_at":"2026-01-01T00:00:00Z"});
    assert_eq!(
        send(&app, "POST", "/user/update", ADMIN, forged).await.0,
        StatusCode::BAD_REQUEST,
        "only sign-in stamps the last sign-in"
    );
    assert_eq!(
        ok(
            &app,
            "GET",
            "/team/list?page=2&page_size=1",
            ADMIN,
            Value::Null
        )
        .await,
        json!([])
    );
    for path in ["/team/list?page=0", "/spend/logs/v2?page_size=bad"] {
        assert_eq!(
            send(&app, "GET", path, ADMIN, Value::Null).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    let key = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"design","models":[alias]}),
    )
    .await;
    let credential = key["key"].as_str().unwrap();
    let key_ref = json!({"key":key["token"]});
    assert_eq!(
        ok(&app, "GET", "/v1/models/tools", credential, Value::Null).await["id"],
        alias
    );
    for (method, path, body) in [
        (
            "GET",
            "/key/list?page=1&page_size=100&return_full_object=true",
            Value::Null,
        ),
        (
            "POST",
            "/key/update",
            json!({"key":key["token"],"key_alias":"dev-key"}),
        ),
        ("POST", "/key/block", key_ref.clone()),
        ("POST", "/key/unblock", key_ref),
        ("GET", "/spend/logs/v2?page=1&page_size=100", Value::Null),
    ] {
        ok(&app, method, path, ADMIN, body).await;
    }
    ok(&app, "GET", "/key/info", credential, Value::Null).await;
    assert_eq!(
        send(
            &app,
            "POST",
            "/model/delete",
            credential,
            json!({"id":"deployment-one"})
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    for (path, body) in [
        ("/key/delete", json!({"keys":[key["token"]]})),
        ("/user/delete", user),
        ("/team/delete", team),
        ("/budget/delete", budget),
        ("/model/delete", json!({"id":"deployment-one"})),
    ] {
        ok(&app, "POST", path, ADMIN, body).await;
    }
    assert!(store.get("models", alias).await.unwrap().is_none());
    assert!(
        store
            .get("deployment_ids", "deployment-one")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(store.list("provider_secret").await.unwrap().len(), 1);
}
