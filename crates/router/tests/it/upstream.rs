use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub struct Upstream {
    pub address: String,
    pub ca: Vec<u8>,
    pub count: Arc<AtomicUsize>,
    handle: axum_server::Handle<std::net::SocketAddr>,
}
impl Drop for Upstream {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}
impl Upstream {
    pub async fn serve() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".into(), "127.0.0.1".into()])
            .unwrap();
        let ca = cert.cert.pem().into_bytes();
        let tls = axum_server::tls_rustls::RustlsConfig::from_der(
            vec![cert.cert.der().to_vec()],
            cert.key_pair.serialize_der(),
        )
        .await
        .unwrap();
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        socket.set_nonblocking(true).unwrap();
        let address = format!("https://{}/v1", socket.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route("/v1/chat/completions", post(chat).get(echo_route))
            .fallback(echo_route)
            .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024))
            .with_state(count.clone());
        let handle = axum_server::Handle::new();
        let server = axum_server::from_tcp_rustls(socket, tls)
            .unwrap()
            .handle(handle.clone())
            .serve(app.into_make_service());
        tokio::spawn(server);
        Self {
            address,
            ca,
            count,
            handle,
        }
    }
}
async fn echo_route(method: axum::http::Method, uri: axum::http::Uri) -> Json<Value> {
    Json(json!({"method": method.as_str(), "uri": uri.to_string()}))
}

async fn chat(
    State(count): State<Arc<AtomicUsize>>,
    headers: HeaderMap,
    Json(v): Json<Value>,
) -> Response {
    if headers.get("authorization").and_then(|v| v.to_str().ok())
        != Some("Bearer provider-fixture-token")
        || headers.contains_key("cookie")
        || v["model"] != "actual-model"
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    count.fetch_add(1, Ordering::SeqCst);
    if v["messages"][0]["content"] == "large exchange" {
        let mut reply = vec![b'R'; 17 * 1024 * 1024];
        reply.extend_from_slice(b" response tail");
        return reply.into_response();
    }
    if v["messages"][0]["content"] == "provider diagnostic" {
        let diagnostic = headers["authorization"].to_str().unwrap();
        return (
            StatusCode::BAD_GATEWAY,
            Json(json!({"error":{"message":diagnostic}})),
        )
            .into_response();
    }
    let usage = json!({"prompt_tokens":10,"completion_tokens":2,"prompt_tokens_details":{"cached_tokens":4}});
    if v["stream"] == true {
        let data = format!(
            "data: {}\n\ndata: [DONE]\n\n",
            json!({"choices":[],"usage":usage})
        );
        return ([("content-type", "text/event-stream")], data).into_response();
    }
    Json(json!({"choices":[{"message":{"role":"assistant","content":"fixture"}}],"usage":usage}))
        .into_response()
}
