use axum::{
    Extension, Json, Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_record_store::RecordStore;
use bochi_ai_routes::subscriptions::router;
use bochi_ai_subscriptions as subscriptions;
use serde_json::{Value, json};
use std::collections::HashMap;
use tower::ServiceExt;

// The provider accepts only the Codex CLI's own client and returns an ID token naming the user.
async fn token(axum::Form(form): axum::Form<HashMap<String, String>>) -> Response {
    if form.get("client_id").map(String::as_str) != Some("app_EMoamEEZ73f0CkXaXp7hrann")
        || form.get("redirect_uri").map(String::as_str)
            != Some("http://localhost:1455/auth/callback")
        || !form.contains_key("code_verifier")
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if form.get("code").map(String::as_str) == Some("refused") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let claims = json!({"email":"Ada@Example.test",
        "https://api.openai.com/auth":{"chatgpt_plan_type":"pro","chatgpt_account_id":"up-1"}});
    let id_token = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(claims.to_string()));
    Json(
        json!({"access_token":"upstream-access","refresh_token":"upstream-refresh",
        "expires_in":3600,"id_token":id_token}),
    )
    .into_response()
}

pub(super) async fn send(
    app: &Router,
    method: &str,
    path: &str,
    body: Value,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(format!("/api/admin{path}"))
        .header("content-type", "application/json")
        .body(if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        })
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

pub(super) fn pasted(state: &Value, code: &str) -> Value {
    let state = state.as_str().unwrap();
    json!({"response": format!("http://localhost:1455/auth/callback?code={code}&scope=openid&state={state}")})
}

/// A fake OpenAI token endpoint over TLS and the subscription routes wired to it.
pub(super) struct Harness {
    pub app: Router,
    pub other: Router,
    pub store: RecordStore,
    handle: axum_server::Handle<std::net::SocketAddr>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
    _tmp: tempfile::TempDir,
}

impl Harness {
    pub(super) async fn start() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let cert = rcgen::generate_simple_self_signed(vec!["auth.openai.com".to_owned()]).unwrap();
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
        let peer = Router::new().route("/oauth/token", post(token));
        let task = tokio::spawn(
            axum_server::from_tcp_rustls(listener, tls)
                .unwrap()
                .handle(handle.clone())
                .serve(peer.into_make_service()),
        );
        let client = subscriptions::client_builder()
            .add_root_certificate(reqwest::Certificate::from_der(&roots).unwrap())
            .resolve("auth.openai.com", addr)
            .build()
            .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&tmp.path().join("test.db"), &[23; 32])
            .await
            .unwrap();
        let base = router(
            store.clone(),
            subscriptions::Transport {
                compatible: Some(client.clone()),
                subscription: Some(client),
            },
        );
        Self {
            app: base.clone().layer(Extension("operator".to_owned())),
            other: base.layer(Extension("another-admin".to_owned())),
            store,
            handle,
            task,
            _tmp: tmp,
        }
    }

    pub(super) async fn stop(self) {
        self.handle.shutdown();
        self.task.await.unwrap().unwrap();
    }
}

#[tokio::test]
async fn one_sign_in_creates_the_provider_and_an_account_named_by_its_email() {
    let harness = Harness::start().await;
    let (app, other, store) = (
        harness.app.clone(),
        harness.other.clone(),
        harness.store.clone(),
    );

    let (s, tiles) = send(&app, "GET", "/provider-catalog", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        tiles
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["kind"] == "codex" && t["plans"].as_array().unwrap().len() > 1)
    );

    let (s, _) = send(
        &app,
        "POST",
        "/subscriptions/connect",
        json!({"kind":"compatible"}),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, start) = send(
        &app,
        "POST",
        "/subscriptions/connect",
        json!({"kind":"codex"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(start["provider"], "codex");
    assert!(
        start["authorization_url"]
            .as_str()
            .unwrap()
            .contains("client_id=app_EMoamEEZ73f0CkXaXp7hrann")
    );
    let state = &start["state"];
    let status_path = format!("/subscriptions/connect/{}", state.as_str().unwrap());
    let callback = format!("{status_path}/callback");
    assert_eq!(
        send(&app, "GET", &status_path, Value::Null).await.1["status"],
        "pending"
    );
    assert_eq!(
        send(&other, "GET", &status_path, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(&other, "POST", &callback, pasted(state, "c1")).await.0,
        StatusCode::NOT_FOUND
    );
    let foreign =
        json!({"response":"http://localhost:1455/auth/callback?code=c1&state=another-state-value"});
    assert_eq!(
        send(&app, "POST", &callback, foreign).await.0,
        StatusCode::BAD_REQUEST
    );
    // Not this sign-in's redirect: refused, and the sign-in stays open for the right address.
    let elsewhere = pasted(state, "c1")["response"]
        .as_str()
        .unwrap()
        .replace("localhost:1455", "example.test");
    let (s, refused) = send(&app, "POST", &callback, json!({"response": elsewhere})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("That is not the address this sign-in ends on")
    );
    assert_eq!(
        send(&app, "GET", &status_path, Value::Null).await.1["status"],
        "pending"
    );

    let (s, done) = send(&app, "POST", &callback, pasted(state, "c1")).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(done["account"], "codex-ada-example-test");
    assert_eq!(
        (done["created"].clone(), done["email"].clone()),
        (json!(true), json!("ada@example.test"))
    );
    assert_eq!(
        (done["plan"].clone(), done["plan_source"].clone()),
        (json!("pro"), json!("detected"))
    );
    assert_eq!(
        send(&app, "GET", &status_path, Value::Null).await.1["status"],
        "connected"
    );
    assert_eq!(
        send(&app, "POST", &callback, pasted(state, "c1")).await.0,
        StatusCode::CONFLICT
    );
    let account = store
        .get("subscriptions", "codex-ada-example-test")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(account.data["email"], "ada@example.test");
    assert!(
        subscriptions::subscription_credentials::get(&store, "codex-ada-example-test")
            .await
            .unwrap()
            .configured
    );

    // Signing in again as the same person replaces the credential on the same account.
    let (_, again) = send(
        &app,
        "POST",
        "/subscriptions/connect",
        json!({"provider":"codex","plan":"plus"}),
    )
    .await;
    let (s, done) = send(
        &app,
        "POST",
        &format!(
            "/subscriptions/connect/{}/callback",
            again["state"].as_str().unwrap()
        ),
        pasted(&again["state"], "c2"),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (done["account"].clone(), done["created"].clone()),
        (json!("codex-ada-example-test"), json!(false))
    );
    assert_eq!(store.list("subscriptions").await.unwrap().len(), 1);

    // A refused code ends the sign-in, and polling reports why.
    let (_, refused) = send(
        &app,
        "POST",
        "/subscriptions/connect",
        json!({"kind":"codex"}),
    )
    .await;
    let path = format!(
        "/subscriptions/connect/{}",
        refused["state"].as_str().unwrap()
    );
    assert_eq!(
        send(
            &app,
            "POST",
            &format!("{path}/callback"),
            pasted(&refused["state"], "refused")
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        send(&app, "GET", &path, Value::Null).await.1["status"],
        "failed"
    );

    let (s, models) = send(&app, "GET", "/providers/codex/models", Value::Null).await;
    assert_eq!(
        (s, models["source"].clone()),
        (StatusCode::OK, json!("catalog"))
    );
    harness.stop().await;
}
