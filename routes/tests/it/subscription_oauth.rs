use axum::{
    Extension, Json, Router,
    body::{Body, to_bytes},
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_routes::subscriptions::router;
use bochi_ai_subscriptions as subscriptions;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::sync::Notify;
use tower::ServiceExt;

#[derive(Default)]
struct Provider {
    received: Notify,
    release: Notify,
    refreshes: AtomicUsize,
    redirects: AtomicUsize,
    rotated_token_attempts: AtomicUsize,
    quota_count: AtomicUsize,
    quota_started: Notify,
    quota_release: Notify,
}
async fn token(
    State(s): State<Arc<Provider>>,
    axum::Form(form): axum::Form<std::collections::HashMap<String, String>>,
) -> Response {
    if form.get("client_id").map(String::as_str) != Some("test-portal") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match form.get("refresh_token").map(String::as_str) {
        Some("rotating-token") => {
            s.refreshes.fetch_add(1, Ordering::SeqCst);
            s.received.notify_one();
            s.release.notified().await;
            Json(json!({"access_token":"upstream-after","refresh_token":"second-token","expires_in":3600})).into_response()
        }
        Some("second-token") => {
            s.rotated_token_attempts.fetch_add(1, Ordering::SeqCst);
            Redirect::temporary("https://redirect.example/leak").into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}
async fn quota(State(s): State<Arc<Provider>>, headers: HeaderMap) -> Response {
    if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some("Bearer upstream-after") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let sequence = s.quota_count.fetch_add(1, Ordering::SeqCst);
    if sequence == 1 {
        s.quota_started.notify_one();
        s.quota_release.notified().await;
    }
    Json(json!({"rate_limit":{"primary_window":{"used_percent":17 + sequence,"reset_after_seconds":40},"secondary_window":{"used_percent":33,"reset_after_seconds":500}}})).into_response()
}
async fn call(router: Router, path: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::post(format!("/api/admin{path}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn rotating_oauth_tokens_and_probing_quota_through_the_operator_router() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let dns = ["auth.openai.com", "chatgpt.com", "redirect.example"];
    let cert =
        rcgen::generate_simple_self_signed(dns.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
            .unwrap();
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
    let service = Arc::new(Provider::default());
    let peer = Router::new()
        .route(
            "/native/models",
            get(|headers: HeaderMap| async move {
                if headers
                    .get("x-api-key")
                    .is_some_and(|v| v == "test-native-key")
                    && headers.get("anthropic-version").is_some()
                {
                    Json(json!({"data":[]})).into_response()
                } else if headers
                    .get("x-goog-api-key")
                    .is_some_and(|v| v == "test-native-key")
                {
                    Json(json!({"models":[]})).into_response()
                } else {
                    StatusCode::UNAUTHORIZED.into_response()
                }
            }),
        )
        .route("/oauth/token", post(token))
        .route("/backend-api/wham/usage", get(quota))
        .route(
            "/leak",
            post(|State(s): State<Arc<Provider>>| async move {
                s.redirects.fetch_add(1, Ordering::SeqCst);
                StatusCode::OK
            }),
        )
        .with_state(service.clone());
    let handle = axum_server::Handle::new();
    let server = axum_server::from_tcp_rustls(listener, tls)
        .unwrap()
        .handle(handle.clone())
        .serve(peer.into_make_service());
    let task = tokio::spawn(server);
    let mut builder = subscriptions::client_builder()
        .add_root_certificate(reqwest::Certificate::from_der(&roots).unwrap());
    for host in dns {
        builder = builder.resolve(host, addr);
    }
    let client = builder.build().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&tmp.path().join("test.db"), &[17; 32])
        .await
        .unwrap();
    store
        .put("providers", "upstream", json!({"kind":"codex","oauth_client_id":"test-portal","redirect_uri":"https://console.example/callback"}), None)
        .await
        .unwrap();
    store
        .put(
            "subscriptions",
            "acct",
            json!({"provider":"upstream","plan":"pro"}),
            None,
        )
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
    for (auth, header) in [
        ("anthropic_api_key", "x-api-key"),
        ("google_api_key", "x-goog-api-key"),
    ] {
        let id = format!("native-{auth}");
        let config =
            json!({"kind":"compatible","base_url":"https://chatgpt.com/native","auth":auth});
        subscriptions::validate_record("providers", &config).unwrap();
        store.put("providers", &id, config, None).await.unwrap();
        let (status, _) = call(
            app.clone(),
            &format!("/providers/{id}/credential"),
            json!({"token":"test-native-key"}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            call(app.clone(), &format!("/providers/{id}/test"), json!({}))
                .await
                .0,
            StatusCode::OK
        );
        let dst = subscriptions::resolve(&store, &format!("provider:{id}"), "model", None)
            .await
            .unwrap();
        assert_eq!(dst.auth_header, header);
    }
    let credential =
        json!({"tokens":{"access_token":"upstream-before","refresh_token":"rotating-token"}});
    let (s, _) = call(
        app.clone(),
        "/subscriptions/import",
        json!({"kind":"codex","into":{"account":"acct"},"credential":credential}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let enrolled = subscriptions::subscription_credentials::get(&store, "acct")
        .await
        .unwrap();
    assert!(enrolled.configured);
    let first = tokio::spawn(call(app.clone(), "/subscriptions/acct/refresh", json!({})));
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        service.received.notified(),
    )
    .await
    .unwrap();
    let (s, _) = call(app.clone(), "/subscriptions/acct/refresh", json!({})).await;
    assert_eq!(s, StatusCode::CONFLICT);
    service.release.notify_one();
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
    assert_eq!(service.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(
        subscriptions::subscription_credentials::get(&store, "acct")
            .await
            .unwrap(),
        enrolled
    );
    let (s, q) = call(app.clone(), "/subscriptions/acct/quota", json!({})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(q["windows"][1]["remaining_percent"], 67.0);
    let slow = tokio::spawn(call(app.clone(), "/subscriptions/acct/quota", json!({})));
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        service.quota_started.notified(),
    )
    .await
    .unwrap();
    let (s, latest) = call(app.clone(), "/subscriptions/acct/quota", json!({})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(latest["windows"][0]["remaining_percent"], 81.0);
    service.quota_release.notify_one();
    assert_eq!(slow.await.unwrap().0, StatusCode::CONFLICT);
    let credential = store.list("sub_secret").await.unwrap().pop().unwrap();
    let sealed = credential.data["sealed"].as_str().unwrap();
    assert_eq!(
        call(app.clone(), "/subscriptions/acct/refresh", json!({}))
            .await
            .0,
        StatusCode::BAD_GATEWAY
    );
    assert_eq!(service.redirects.load(Ordering::SeqCst), 0);
    assert_eq!(service.rotated_token_attempts.load(Ordering::SeqCst), 1);
    let retained = store
        .get("sub_secret", &credential.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retained.data["sealed"], sealed);
    handle.shutdown();
    task.await.unwrap().unwrap();
}
