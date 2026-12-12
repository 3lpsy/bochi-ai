use super::{
    model_gateway::{ADMIN, ok, send},
    upstream::Upstream,
};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

// A pool with a metered fallback may bill, so its models need prices; only the fallback charges.
#[tokio::test]
async fn a_pool_fallback_needs_priced_models_and_bills_only_what_it_serves() {
    let up = Upstream::serve().await;
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("data.sqlite"), &[41; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), Some(&up.ca), None).unwrap();
    let app = bochi_ai_router::router(
        store.clone(),
        access,
        gateway,
        dir.path().to_owned(),
        None,
        Default::default(),
    );
    let create = |kind: &'static str, id: &'static str, data: Value| {
        let app = app.clone();
        async move {
            let path = format!("/api/admin/records/{kind}");
            ok(&app, "POST", &path, ADMIN, json!({"id":id,"data":data})).await;
        }
    };
    create(
        "providers",
        "hosted",
        json!({"kind":"compatible","auth":"bearer","base_url":up.address,"metered":true}),
    )
    .await;
    let credential = json!({"token":"provider-fixture-token"});
    ok(
        &app,
        "POST",
        "/api/admin/providers/hosted/credential",
        ADMIN,
        credential,
    )
    .await;
    create("providers", "plan", json!({"kind":"codex"})).await;
    // The only member has no sign-in, so every request goes to the fallback.
    create(
        "subscriptions",
        "signed-out",
        json!({"provider":"plan","plan":"pro"}),
    )
    .await;
    create(
        "pools",
        "plan-pro",
        json!({"provider":"plan","plan":"pro","members":[{"account":"signed-out"}],"fallback":"hosted"}),
    )
    .await;
    let model = |input: u64, output: u64| {
        json!({"target":"pool:plan-pro","upstream_model":"actual-model","max_output_tokens":24,
            "input_micros_per_million":input,"output_micros_per_million":output,"enabled":true})
    };
    create("models", "unpriced", model(0, 0)).await;
    create("models", "priced", model(1_000_000, 2_000_000)).await;
    let team = json!({"team_id":"lab","models":["unpriced","priced"],"max_budget":1.0});
    ok(&app, "POST", "/team/new", ADMIN, team).await;
    create("policies", "lab", json!({"allow_hosted":true})).await;
    let issued = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"lab","models":["unpriced","priced"]}),
    )
    .await;
    let key = issued["key"].as_str().unwrap();
    let chat = |model: &str| json!({"model":model,"messages":[{"role":"user","content":"hi"}]});

    let (status, body) = send(&app, "POST", "/v1/chat/completions", key, chat("unpriced")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.contains("configure pricing"), "{body}");
    assert_eq!(up.count.load(Ordering::SeqCst), 0);

    let reply = ok(&app, "POST", "/v1/chat/completions", key, chat("priced")).await;
    assert_eq!(reply["choices"][0]["message"]["content"], "fixture");
    assert_eq!(up.count.load(Ordering::SeqCst), 1);
    let rows = store.list("requests").await.unwrap();
    let served = rows.iter().find(|r| r.data["model"] == "priced").unwrap();
    assert_eq!(served.data["account"], "hosted");
    assert!(served.data["spend_micros"].as_i64().unwrap() > 0);
}
