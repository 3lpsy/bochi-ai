use super::upstream::Upstream;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use tower::ServiceExt;
pub(super) const ADMIN: &str = "isolated-gateway-operator-test-key";
pub(super) async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, String) {
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    let code = response.status();
    (
        code,
        String::from_utf8(
            to_bytes(response.into_body(), 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap(),
    )
}
pub(super) async fn ok(app: &Router, method: &str, path: &str, token: &str, body: Value) -> Value {
    let (status, s) = send(app, method, path, token, body).await;
    assert!(status.is_success(), "{method} {path} {status}: {s}");
    serde_json::from_str(&s).unwrap()
}
async fn captured(app: &Router, needle: &str) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        loop {
            let page = ok(
                app,
                "POST",
                "/api/admin/request-captures/search",
                ADMIN,
                json!({"search":needle}),
            )
            .await;
            if let Some(id) = page["items"][0]["request_id"].as_str() {
                return ok(
                    app,
                    "GET",
                    &format!("/api/admin/request-captures/{id}"),
                    ADMIN,
                    Value::Null,
                )
                .await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("capture was not persisted")
}
#[tokio::test]
async fn metered_requests_stream_and_commit_only_to_the_authorized_team() {
    let up = Upstream::serve().await;
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("data.sqlite"), &[12; 32])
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
    let provider=ok(&app,"POST","/api/admin/records/providers",ADMIN,json!({"id":"example","data":{"kind":"compatible","auth":"bearer","base_url":up.address,"metered":true}})).await;
    assert!(provider["data"].get("token").is_none());
    ok(
        &app,
        "POST",
        "/api/admin/providers/example/credential",
        ADMIN,
        json!({"token":"provider-fixture-token"}),
    )
    .await;
    let creds = store.list("provider_secret").await.unwrap();
    assert_eq!(creds.len(), 1);
    assert!(!creds[0].data.to_string().contains("provider-fixture-token"));
    ok(
        &app,
        "POST",
        "/team/new",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"],"max_budget":1.0}),
    )
    .await;
    ok(&app,"POST","/api/admin/records/models",ADMIN,json!({"id":"assistant","data":{"target":"provider:example","upstream_model":"actual-model","max_output_tokens":24,"input_micros_per_million":1000000,"output_micros_per_million":2000000,"enabled":true}})).await;
    let issued = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"]}),
    )
    .await;
    let key = issued["key"].as_str().unwrap();
    let models = ok(&app, "GET", "/v1/models", key, Value::Null).await;
    assert_eq!(models["data"][0]["id"], "assistant");
    let req = json!({"model":"assistant","messages":[{"role":"user","content":"fixture input"}]});
    let response = ok(&app, "POST", "/v1/chat/completions", key, req.clone()).await;
    assert_eq!(response["choices"][0]["message"]["content"], "fixture");
    ok(
        &app,
        "POST",
        "/api/admin/records/settings",
        ADMIN,
        json!({"id":"gateway","data":{"full_request_logging":true}}),
    )
    .await;
    let mut stream = req.clone();
    stream["stream"] = json!(true);
    let (status, sse) = send(&app, "POST", "/v1/chat/completions", key, stream.clone()).await;
    assert_eq!(status, 200);
    assert!(sse.contains("data: [DONE]"));
    let entry = captured(&app, "fixture input").await;
    assert_eq!(entry["content"]["request"]["data"], stream.to_string());
    assert_eq!(entry["content"]["response"]["data"], sse);
    let logs = ok(
        &app,
        "GET",
        "/api/admin/requests?search=chat&team=lab",
        ADMIN,
        Value::Null,
    )
    .await;
    assert_eq!(logs["total"], 2);
    assert_eq!(logs["items"][0]["model"], "assistant");
    assert!(logs["items"][0].get("decisions").is_none());
    for (path, credential, expected) in [
        ("/api/admin/requests", key, StatusCode::UNAUTHORIZED),
        ("/api/admin/requests?page=0", ADMIN, StatusCode::BAD_REQUEST),
        (
            "/api/admin/requests?outcome=partial",
            ADMIN,
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(
            send(&app, "GET", path, credential, Value::Null).await.0,
            expected
        );
    }
    let usage = ok(&app, "GET", "/api/admin/usage", ADMIN, Value::Null).await;
    let row = &usage["rows"][0];
    assert_eq!(row["requests"], 2);
    assert_eq!(row["cached_tokens"], 8);
    assert_eq!(row["spend_micros"], 28);
    assert_eq!(
        send(
            &app,
            "GET",
            "/api/admin/records/providers",
            key,
            Value::Null
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert!(
        send(
            &app,
            "POST",
            "/v1/responses",
            key,
            json!({"model":"assistant","previous_response_id":"foreign"})
        )
        .await
        .0
        .is_client_error()
    );
    assert!(
        send(
            &app,
            "GET",
            "/api/admin/records/provider_secret",
            ADMIN,
            Value::Null
        )
        .await
        .0
        .is_client_error()
    );
    let diagnostic =
        json!({"model":"assistant","messages":[{"role":"user","content":"provider diagnostic"}]});
    let (status, _) = send(&app, "POST", "/v1/chat/completions", key, diagnostic).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let entry = captured(&app, "provider diagnostic").await;
    let body = entry["content"]["response"]["data"].as_str().unwrap();
    assert!(body.contains("Bearer ***"));
    assert!(!entry.to_string().contains("provider-fixture-token"));

    ok(
        &app,
        "POST",
        "/api/admin/records/policies",
        ADMIN,
        json!({"id":"lab","data":{"tpm":50000000}}),
    )
    .await;
    large_exchange(&app, key).await;
    ok(
        &app,
        "POST",
        "/key/block",
        ADMIN,
        json!({"key":issued["token"]}),
    )
    .await;
    assert!(
        !send(&app, "POST", "/v1/chat/completions", key, req)
            .await
            .0
            .is_success()
    );
    assert_eq!(up.count.load(Ordering::SeqCst), 4);
}

async fn large_exchange(app: &Router, key: &str) {
    let pad = "r".repeat(17 * 1024 * 1024);
    // A provider-run tool makes the estimate use the model limit, not the 17 MiB of padding.
    let body=json!({"model":"assistant","messages":[{"role":"user","content":"large exchange"}],"tools":[{"type":"web_search"}],"padding":pad,"tail":"request tail"}).to_string();
    let size = body.len();
    let req = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {key}"))
        .body(Body::from(body))
        .unwrap();
    let reply = app.clone().oneshot(req).await.unwrap();
    if !reply.status().is_success() {
        let status = reply.status();
        let error = to_bytes(reply.into_body(), 4096).await.unwrap();
        panic!(
            "large fixture request returned {status}: {}",
            String::from_utf8_lossy(&error)
        );
    }
    let id = reply.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_string();
    let response_size = to_bytes(reply.into_body(), 18 * 1024 * 1024)
        .await
        .unwrap()
        .len();
    let path = format!("/api/admin/request-captures/{id}");
    tokio::time::timeout(std::time::Duration::from_secs(180), async {
        loop {
            let page = ok(
                app,
                "POST",
                "/api/admin/request-captures/search",
                ADMIN,
                json!({"request_id":id}),
            )
            .await;
            if page["items"][0]["request_id"] == id {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("large exchange was not published");
    for (side, bytes, marker) in [
        ("request", size, "request tail"),
        ("response", response_size, "response tail"),
    ] {
        let body = ok(
            app,
            "GET",
            &format!("{path}/body/{side}?offset={}", bytes - 64),
            ADMIN,
            Value::Null,
        )
        .await;
        assert_eq!(body["total_bytes"], bytes);
        assert_eq!(body["truncated"], false);
        assert!(body["data"].as_str().unwrap().contains(marker));
    }
}
