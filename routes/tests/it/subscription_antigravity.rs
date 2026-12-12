use super::subscription_connect::send;
use axum::{
    Extension, Json, Router,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_routes::subscriptions::router;
use bochi_ai_subscriptions as subscriptions;
use serde_json::{Value, json};
use std::collections::HashMap;

const HOSTS: [&str; 3] = [
    "oauth2.googleapis.com",
    "www.googleapis.com",
    "daily-cloudcode-pa.googleapis.com",
];

// Google's token endpoint wants the installed-app secret on both grants and returns no
// refresh token when refreshing.
async fn token(axum::Form(form): axum::Form<HashMap<String, String>>) -> Response {
    let field = |name: &str| form.get(name).map(String::as_str);
    if !field("client_id").is_some_and(|id| id.ends_with(".apps.googleusercontent.com"))
        || !field("client_secret").is_some_and(|s| s.starts_with("GOCSPX-"))
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match field("grant_type") {
        Some("authorization_code")
            if field("redirect_uri") == Some("http://localhost:51121/oauth-callback")
                && form.contains_key("code_verifier") =>
        {
            Json(
                json!({"access_token":"google-access","refresh_token":"google-refresh",
                "expires_in":3599,"token_type":"Bearer"}),
            )
            .into_response()
        }
        Some("refresh_token") if field("refresh_token") == Some("google-refresh") => {
            Json(json!({"access_token":"google-access-2","expires_in":3599})).into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

fn is_signed_in(headers: &HeaderMap) -> bool {
    let value = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    value("authorization").starts_with("Bearer google-access")
        && value("user-agent").starts_with("antigravity/")
}

async fn userinfo(headers: HeaderMap) -> Response {
    if !is_signed_in(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(json!({"id":"1","email":"Ada@Example.test","verified_email":true})).into_response()
}

// A paid account that Antigravity has not given a project yet.
async fn load(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    if !is_signed_in(&headers) || body["metadata"]["ideType"] != "ANTIGRAVITY" {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(json!({"currentTier":{"id":"free-tier"},"paidTier":{"id":"g1-pro-tier"}})).into_response()
}

async fn onboard(Json(body): Json<Value>) -> Response {
    if body["tierId"] != "g1-pro-tier" {
        return StatusCode::BAD_REQUEST.into_response();
    }
    Json(json!({"name":"operations/op-1","done":false})).into_response()
}

async fn operation() -> Json<Value> {
    Json(json!({"name":"operations/op-1","done":true,
        "response":{"cloudaicompanionProject":{"id":"ada-lab-4821"}}}))
}

async fn models(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    if !is_signed_in(&headers) || body["project"] != "ada-lab-4821" {
        return StatusCode::FORBIDDEN.into_response();
    }
    Json(json!({"models":{
        "gemini-x-high":{"displayName":"Gemini X","maxTokens":1048576,"maxOutputTokens":65536},
        "internal-model":{"isInternal":true}}}))
    .into_response()
}

#[tokio::test]
async fn a_google_sign_in_onboards_the_account_and_keeps_its_project_through_refresh() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cert = rcgen::generate_simple_self_signed(HOSTS.map(str::to_owned).to_vec()).unwrap();
    let roots = cert.cert.der().to_vec();
    let tls = axum_server::tls_rustls::RustlsConfig::from_der(
        vec![roots.clone()],
        cert.key_pair.serialize_der(),
    )
    .await
    .unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = axum_server::Handle::new();
    let peer = Router::new()
        .route("/token", post(token))
        .route("/oauth2/v2/userinfo", get(userinfo))
        .route("/v1internal:loadCodeAssist", post(load))
        .route("/v1internal:onboardUser", post(onboard))
        .route("/v1internal/operations/op-1", get(operation))
        .route("/v1internal:fetchAvailableModels", post(models));
    let task = tokio::spawn(
        axum_server::from_tcp_rustls(listener, tls)
            .unwrap()
            .handle(handle.clone())
            .serve(peer.into_make_service()),
    );
    let mut builder = subscriptions::client_builder()
        .add_root_certificate(reqwest::Certificate::from_der(&roots).unwrap());
    for host in HOSTS {
        builder = builder.resolve(host, addr);
    }
    let client = builder.build().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&tmp.path().join("test.db"), &[29; 32])
        .await
        .unwrap();
    let app = router(
        store.clone(),
        subscriptions::Transport {
            compatible: Some(client.clone()),
            subscription: Some(client),
        },
    )
    .layer(Extension("operator".to_owned()));

    let (s, tiles) = send(&app, "GET", "/provider-catalog", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    let tile = tiles
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["kind"] == "antigravity")
        .unwrap();
    assert!(
        tile["sign_in"]["caution"]
            .as_str()
            .unwrap()
            .contains("terms")
    );

    let start = json!({"kind":"antigravity"});
    let (s, start) = send(&app, "POST", "/subscriptions/connect", start).await;
    assert_eq!(s, StatusCode::OK, "{start}");
    let link = url::Url::parse(start["authorization_url"].as_str().unwrap()).unwrap();
    let query: HashMap<_, _> = link.query_pairs().into_owned().collect();
    assert_eq!(link.host_str(), Some("accounts.google.com"));
    assert_eq!(query["access_type"], "offline");
    assert_eq!(
        query["redirect_uri"],
        "http://localhost:51121/oauth-callback"
    );
    assert!(!link.as_str().contains("GOCSPX"));

    let state = start["state"].as_str().unwrap();
    let pasted = json!({"response": format!(
        "http://localhost:51121/oauth-callback?state={state}&code=4/0Ab-c1&scope=email")});
    let callback = format!("/subscriptions/connect/{state}/callback");
    let (s, done) = send(&app, "POST", &callback, pasted).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(done["account"], "antigravity-ada-example-test");
    assert_eq!(
        (&done["email"], &done["plan"], &done["plan_source"]),
        (
            &json!("ada@example.test"),
            &json!("pro"),
            &json!("detected")
        )
    );

    // The listing is only served to the project sign-in found, before and after a refresh.
    for _ in 0..2 {
        let (s, listed) = send(&app, "GET", "/providers/antigravity/models", Value::Null).await;
        assert_eq!((s, &listed["source"]), (StatusCode::OK, &json!("upstream")));
        assert_eq!(listed["models"].as_array().unwrap().len(), 1);
        assert_eq!(listed["models"][0]["max_output_tokens"], 65536);
        let refresh = "/subscriptions/antigravity-ada-example-test/refresh";
        assert_eq!(
            send(&app, "POST", refresh, json!({})).await.0,
            StatusCode::OK
        );
    }
    let quota = "/subscriptions/antigravity-ada-example-test/quota";
    assert_eq!(
        send(&app, "POST", quota, json!({})).await.0,
        StatusCode::BAD_REQUEST
    );
    handle.shutdown();
    task.await.unwrap().unwrap();
}
