use super::{
    model_gateway::{ADMIN, ok, send},
    upstream::Upstream,
};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn conversations_are_opt_in_and_body_access_is_admin_only_and_audited() {
    let upstream = Upstream::serve().await;
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("gateway.db"), &[19; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), Some(&upstream.ca), None).unwrap();
    let app = bochi_ai_router::router(
        store,
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    );
    ok(&app, "POST", "/api/admin/records/providers", ADMIN,
       json!({"id":"provider","data":{"kind":"compatible","auth":"bearer","base_url":upstream.address}})).await;
    ok(
        &app,
        "POST",
        "/api/admin/providers/provider/credential",
        ADMIN,
        json!({"token":"provider-fixture-token"}),
    )
    .await;
    ok(
        &app,
        "POST",
        "/team/new",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"]}),
    )
    .await;
    ok(&app, "POST", "/api/admin/records/models", ADMIN,
       json!({"id":"assistant","data":{"target":"provider:provider","upstream_model":"actual-model","max_output_tokens":24,"enabled":true}})).await;
    let issued = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"]}),
    )
    .await;
    let key = issued["key"].as_str().unwrap();
    let inference = "/v1/chat/completions";
    let prompt = |text| json!({"model":"assistant","messages":[{"role":"user","content":text}]});
    ok(&app, "POST", inference, key, prompt("before opt-in")).await;
    let captures = "/api/admin/request-captures";
    let search = format!("{captures}/search");
    assert!(
        ok(&app, "GET", captures, ADMIN, Value::Null).await["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    ok(&app, "POST", "/api/admin/records/settings", ADMIN,
       json!({"id":"gateway","data":{"full_request_logging":true,"full_request_archive_days":16,"full_request_prune_days":32}})).await;
    ok(&app, "POST", inference, key, prompt("riverside garden")).await;
    let found = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let page = ok(
                &app,
                "POST",
                &search,
                ADMIN,
                json!({"search":"riverside","model":"assistant"}),
            )
            .await;
            if let Some(row) = page["items"].as_array().unwrap().first() {
                break row.clone();
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("captured prompt was not searchable");
    let id = found["request_id"].as_str().unwrap();
    let detail = format!("{captures}/{id}");
    for (method, path, body) in [
        ("GET", detail.clone(), Value::Null),
        (
            "GET",
            format!("{detail}/body/request?offset=0"),
            Value::Null,
        ),
        ("POST", format!("{detail}/restore"), Value::Null),
        ("GET", format!("{captures}/stats"), Value::Null),
        ("POST", search.clone(), json!({})),
    ] {
        assert_eq!(
            send(&app, method, &path, key, body).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    let response = app
        .clone()
        .oneshot(
            Request::get(&detail)
                .header(header::AUTHORIZATION, format!("Bearer {ADMIN}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let entry = ok(&app, "GET", &detail, ADMIN, Value::Null).await;
    assert!(
        entry["content"]["request"]["data"]
            .as_str()
            .unwrap()
            .contains("riverside garden")
    );
    assert!(
        entry["content"]["response"]["data"]
            .as_str()
            .unwrap()
            .contains("fixture")
    );
    let receipt = ok(
        &app,
        "GET",
        "/api/admin/audit?resource=request_captures",
        ADMIN,
        Value::Null,
    )
    .await;
    assert!(
        receipt["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["actor"] == "bootstrap" && e["resource_id"] == id)
    );
    let usage = ok(&app, "GET", "/spend/logs/v2", key, Value::Null)
        .await
        .to_string();
    for text in [&usage, &receipt.to_string()] {
        assert!(!text.contains("riverside garden"));
        assert!(!text.contains("provider-fixture-token"));
    }
    assert!(
        ok(
            &app,
            "POST",
            &search,
            ADMIN,
            json!({"search":"before opt-in"})
        )
        .await["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
