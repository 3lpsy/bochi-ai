type Peer =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{
        OriginalUri, State,
        ws::{Message as Frame, WebSocketUpgrade},
    },
    http::{HeaderMap, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use tower::ServiceExt;

type Frames = Arc<Mutex<Vec<Value>>>;
async fn remote(
    State(frames): State<Frames>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers
        .get("x-goog-api-key")
        .is_none_or(|v| v != "native-test-key")
        || headers.contains_key("authorization")
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let realtime = uri.path() == "/v1/realtime";
    if realtime && uri.query() != Some("model=fixture") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    ws.on_upgrade(move |mut peer|async move{
        while let Some(Ok(Frame::Text(raw)))=peer.recv().await{
            let event:Value=serde_json::from_slice(raw.as_bytes()).unwrap();
            frames.lock().unwrap().push(event.clone());
            if event["type"]!="response.create" || event["input"]=="stall"{continue;}
            let number=frames.lock().unwrap().len();
            let mut response=json!({"type":if realtime{"response.done"}else{"response.incomplete"},"response":{
                "id":format!("resp_{number}"),"object":"response","status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},
                "model":"fixture","output":[],"usage":{"input_tokens":6,"output_tokens":2}}});
            if let Some(lane)=event.get("stream_id"){response["stream_id"]=lane.clone();}
            if peer.send(Frame::Text(response.to_string().into())).await.is_err(){break;}
        }
    })
}
async fn serve(
    app: Router,
    cert: &rcgen::CertifiedKey,
) -> (SocketAddr, axum_server::Handle<SocketAddr>) {
    let tls = axum_server::tls_rustls::RustlsConfig::from_der(
        vec![cert.cert.der().to_vec()],
        cert.key_pair.serialize_der(),
    )
    .await
    .unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = axum_server::Handle::new();
    let server = axum_server::from_tcp_rustls(listener, tls)
        .unwrap()
        .handle(handle.clone())
        .serve(app.into_make_service());
    tokio::spawn(server);
    (addr, handle)
}
struct App {
    store: RecordStore,
    tls: Arc<rustls::ClientConfig>,
    access: Router,
    key: String,
    id: String,
    addr: SocketAddr,
    frames: Frames,
    servers: Vec<axum_server::Handle<SocketAddr>>,
    _dir: tempfile::TempDir,
}
impl Drop for App {
    fn drop(&mut self) {
        for s in &self.servers {
            s.shutdown();
        }
    }
}
const ADMIN: &str = "websocket-test-bootstrap-credential-only";
async fn post(app: &Router, path: &str, value: Value) -> Value {
    let req = Request::post(path)
        .header("authorization", format!("Bearer {ADMIN}"))
        .header("content-type", "application/json")
        .body(Body::from(value.to_string()))
        .unwrap();
    let r = app.clone().oneshot(req).await.unwrap();
    assert!(r.status().is_success(), "{path}: {}", r.status());
    serde_json::from_slice(&to_bytes(r.into_body(), 65536).await.unwrap()).unwrap()
}
impl App {
    async fn new() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let frames = Frames::default();
        let upstream = Router::new()
            .route("/v1/responses", get(remote))
            .route("/v1/realtime", get(remote))
            .with_state(frames.clone());
        let (provider, up) = serve(upstream, &cert).await;
        let dir = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&dir.path().join("socket.db"), &[17; 32])
            .await
            .unwrap();
        let auth = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
        let access = bochi_ai_routes::access::routes(auth.clone());
        let issued = post(
            &access,
            "/key/generate",
            json!({"models":["model"],"max_budget":0.1}),
        )
        .await;
        store.put("models","model",json!({"target":"provider:peer","upstream_model":"fixture","resource_team":"default","enabled":true,"request_micros":3,"input_micros_per_million":1_000_000,"output_micros_per_million":1_000_000,"max_input_tokens":3000,"max_output_tokens":500}),None).await.unwrap();
        let tx = store.begin_write().await.unwrap();
        store
            .put_in(&tx, "target_owner", "provider:peer", json!("default"), None)
            .await
            .unwrap();
        let row=store.put_in(&tx,"providers","peer",json!({"kind":"compatible","enabled":true,"metered":true,"auth":"google_api_key","base_url":format!("https://{provider}/v1")}),None).await.unwrap();
        bochi_ai_subscriptions::set_provider_token_in(&store, &tx, &row, "native-test-key")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let gateway = Gateway::new(
            store.clone(),
            auth.clone(),
            Some(cert.cert.pem().as_bytes()),
            None,
        )
        .unwrap();
        let access = bochi_ai_routes::api(
            store.clone(),
            auth,
            gateway.clone(),
            None,
            Default::default(),
        );
        let (addr, entry) = serve(bochi_ai_routes::inference::routes(gateway), &cert).await;
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.cert.der().clone()).unwrap();
        let tls = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Self {
            store,
            tls: Arc::new(tls),
            access,
            key: issued["key"].as_str().unwrap().into(),
            id: issued["token"].as_str().unwrap().into(),
            addr,
            frames,
            servers: vec![entry, up],
            _dir: dir,
        }
    }
    async fn connect(&self, path: &str) -> Peer {
        let mut req = format!("wss://{}{path}", self.addr)
            .into_client_request()
            .unwrap();
        req.headers_mut().insert(
            "authorization",
            format!("Bearer {}", self.key).parse().unwrap(),
        );
        tokio_tungstenite::connect_async_tls_with_config(
            req,
            None,
            true,
            Some(tokio_tungstenite::Connector::Rustls(self.tls.clone())),
        )
        .await
        .unwrap()
        .0
    }
}
async fn exchange(socket: &mut Peer, event: Value) -> Value {
    socket
        .send(Message::Text(event.to_string().into()))
        .await
        .unwrap();
    let frame = tokio::time::timeout(Duration::from_secs(4), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_slice(frame.into_data().as_ref()).unwrap()
}

#[tokio::test]
async fn first_frame_model_pins_tls_peer_and_rechecks_authorization_on_continuation() {
    let app = App::new().await;
    let mut ws = app.connect("/v1/responses").await;
    let response = exchange(
        &mut ws,
        json!({"type":"response.create","model":"model","stream_id":"main","input":"hello"}),
    )
    .await;
    assert_eq!(response["type"], "response.incomplete");
    assert_eq!(response["stream_id"], "main");
    let id = response["response"]["id"].clone();
    let next=exchange(&mut ws,json!({"type":"response.create","previous_response_id":id,"input":"more","stream_id":"fork"})).await;
    assert_eq!(next["type"], "response.incomplete");
    assert_eq!(app.frames.lock().unwrap().len(), 2);
    let request = app.store.list("requests").await.unwrap();
    assert_eq!(request.len(), 2);
    assert!(
        request
            .iter()
            .all(|r| r.data["spend_micros"] == 11 && r.data["outcome"] == "Succeeded")
    );
    let foreign = exchange(
        &mut ws,
        json!({"type":"response.create","input":"more","previous_response_id":"resp_foreign"}),
    )
    .await;
    assert_eq!(foreign["status"], 400);
    post(&app.access, "/key/block", json!({"key":app.id})).await;
    let refused = exchange(&mut ws, json!({"type":"response.create","input":"again"})).await;
    assert_eq!(refused["status"], 403);
    assert_eq!(app.frames.lock().unwrap().len(), 2);
}
#[tokio::test]
async fn metered_realtime_allows_manual_text_and_refuses_automatic_or_unauthorized_turns() {
    let app = App::new().await;
    post(
        &app.access,
        "/api/admin/records/settings",
        json!({"id":"gateway","data":{"full_request_logging":true}}),
    )
    .await;
    let mut ws = app.connect("/v1/realtime?model=model").await;
    let denied = exchange(
        &mut ws,
        json!({"type":"input_audio_buffer.append","audio":"AAAA"}),
    )
    .await;
    assert_eq!(denied["status"], 400);
    let turn = json!({"type":"response.create","response":{"input":[{"type":"message","role":"user","content":[{"type":"input_text","text":"hello"}]}]}});
    let response = exchange(&mut ws, turn.clone()).await;
    assert_eq!(response["type"], "response.done");
    let records = app.store.list("requests").await.unwrap();
    assert_eq!(records[0].data["spend_micros"], 11);
    let detail = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let req = Request::get(format!("/api/admin/request-captures/{}", records[0].id))
                .header("authorization", format!("Bearer {ADMIN}"))
                .body(Body::empty())
                .unwrap();
            let result = app.access.clone().oneshot(req).await.unwrap();
            if result.status() == StatusCode::OK {
                let body = to_bytes(result.into_body(), 65_536).await.unwrap();
                break serde_json::from_slice::<Value>(&body).unwrap();
            }
            assert_eq!(result.status(), StatusCode::NOT_FOUND);
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the delivered Realtime turn was never captured");
    let body = &detail["content"]["response"];
    assert_eq!(body["truncated"], false);
    assert_eq!(
        serde_json::from_str::<Value>(body["data"].as_str().unwrap()).unwrap(),
        response
    );
    let setup = app.frames.lock().unwrap().clone();
    assert_eq!(setup.len(), 2);
    assert_eq!(
        setup[0]["session"]["audio"]["input"]["turn_detection"],
        Value::Null
    );
    assert_eq!(setup[1]["response"]["output_modalities"], json!(["text"]));
    assert_eq!(setup[1]["response"]["conversation"], "none");
    assert_eq!(setup[1]["response"]["max_output_tokens"], 500);
    post(
        &app.access,
        "/key/update",
        json!({"key":app.id,"max_budget":0.00002}),
    )
    .await;
    let exhausted = exchange(&mut ws, turn).await;
    assert_eq!(exhausted["status"], 429);
    assert_eq!(app.frames.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn timeout_and_credential_rotation_close_the_socket_without_replaying_frames() {
    let app = App::new().await;
    let row = app.store.get("models", "model").await.unwrap().unwrap();
    let mut model = row.data;
    model["timeout_seconds"] = json!(1);
    app.store
        .put("models", "model", model, Some(row.version))
        .await
        .unwrap();
    let mut stalled = app.connect("/v1/responses?model=model").await;
    let timeout = exchange(
        &mut stalled,
        json!({"type":"response.create","input":"stall","max_output_tokens":5}),
    )
    .await;
    assert_eq!(timeout["status"], 504);
    let rows = app.store.list("requests").await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].data["outcome"], "Upstream timeout");
    assert_eq!(rows[0].data["spend_micros"], 3008);
    let mut old = app.connect("/v1/responses?model=model").await;
    let tx = app.store.begin_write().await.unwrap();
    let p = app
        .store
        .get_in(&tx, "providers", "peer")
        .await
        .unwrap()
        .unwrap();
    bochi_ai_subscriptions::set_provider_token_in(&app.store, &tx, &p, "replacement-test-key")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let rotated = exchange(&mut old, json!({"type":"response.create","input":"hello"})).await;
    assert_eq!(rotated["status"], 503);
    assert_eq!(app.frames.lock().unwrap().len(), 1);
}
