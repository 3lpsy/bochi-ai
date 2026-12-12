use crate::{RequestLog, log_requests};
use axum::{Router, body::Body, http::Request, middleware, routing::post};
use opentelemetry_sdk::trace::{Sampler, SdkTracerProvider};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// The request line names the trace the server span started, and a slow answer adds a warning.
#[tokio::test]
async fn a_request_line_carries_its_trace_id_and_a_slow_one_warns() {
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::AlwaysOn)
        .build();
    opentelemetry::global::set_tracer_provider(provider);
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let app = Router::new()
        .route(
            "/slow",
            post(|| async { tokio::time::sleep(Duration::from_millis(20)).await }),
        )
        .layer(middleware::from_fn_with_state(
            RequestLog {
                slow_request_ms: 10,
            },
            log_requests,
        ))
        .layer(middleware::from_fn_with_state(
            true,
            bochi_ai_telemetry::trace_request,
        ));
    let request = Request::post("/slow").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let parent = response.headers()["traceparent"].to_str().unwrap();
    let trace_id = format!("trace_id=\"{}\"", parent.split('-').nth(1).unwrap());

    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let request_line = text.lines().find(|l| l.contains(" request status=200"));
    let request_line = request_line.unwrap_or_else(|| panic!("no request line in {text}"));
    assert!(request_line.contains(&trace_id), "{request_line}");
    assert!(request_line.contains("route=/slow"), "{request_line}");
    let slow = text
        .lines()
        .find(|l| l.contains("WARN") && l.contains("slow request"));
    let slow = slow.unwrap_or_else(|| panic!("no slow request warning in {text}"));
    assert!(slow.contains(&trace_id), "{slow}");
}
