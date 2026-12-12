use std::sync::{Arc, Mutex};

use bochi_ai_config::TracingSettings;
use opentelemetry::{
    Context, KeyValue,
    trace::{
        Span, SpanContext, SpanId, TraceContextExt, TraceFlags, TraceId, TraceState, Tracer,
        TracerProvider,
    },
};
use opentelemetry_sdk::{
    Resource,
    error::OTelSdkResult,
    trace::{Sampler, SdkTracerProvider, SpanData, SpanExporter},
};

use crate::{
    TracingRuntime, context, headers,
    processor::{Processor, State},
};

#[derive(Clone, Debug)]
struct Capture(Arc<Mutex<Vec<SpanData>>>);

impl SpanExporter for Capture {
    async fn export(&self, spans: Vec<SpanData>) -> OTelSdkResult {
        self.0.lock().unwrap().extend(spans);
        Ok(())
    }
}

#[test]
fn disabled_runtime_does_not_read_export_credentials_or_create_a_worker() {
    let settings = TracingSettings {
        endpoint: "not a URL".into(),
        headers_file: Some("/does/not/exist".into()),
        sample_rate: f64::NAN,
        ..Default::default()
    };
    let runtime = TracingRuntime::new(&settings, "9.8.7", None).unwrap();
    assert!(!runtime.is_enabled());
    assert_eq!(runtime.statistics().queued, 0);
}

#[test]
fn traceparent_requires_the_exact_supported_format_and_nonzero_ids() {
    let valid = "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01";
    let parent = context::parse_parent(valid).unwrap();
    assert_eq!(
        parent.trace_id().to_string(),
        "0123456789abcdef0123456789abcdef"
    );
    assert!(parent.is_remote());
    for value in [
        "",
        "00-00000000000000000000000000000000-0123456789abcdef-01",
        "00-0123456789abcdef0123456789abcdef-0000000000000000-01",
        "01-0123456789abcdef0123456789abcdef-0123456789abcdef-01",
        "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01,secret",
        "00-0123456789abcdef0123456789abcdeF-0123456789abcdef-01",
    ] {
        assert!(context::parse_parent(value).is_none(), "{value}");
    }
}

#[test]
fn duplicate_parent_headers_and_all_baggage_are_ignored() {
    let value = "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01";
    let mut headers = http::HeaderMap::new();
    headers.append("traceparent", value.parse().unwrap());
    headers.insert("baggage", "email=private@example.invalid".parse().unwrap());
    let context = context::parent(&headers);
    assert!(context.span().span_context().is_valid());
    headers.append("traceparent", value.parse().unwrap());
    assert!(!context::parent(&headers).span().span_context().is_valid());
}

#[test]
fn private_headers_reject_duplicates_controls_transport_fields_and_non_strings() {
    for bytes in [
        br#"{"Authorization":"first","authorization":"second"}"#.as_slice(),
        br#"{"Authorization":"first","Authorization":"second"}"#,
        br#"{"Host":"redirect.example"}"#,
        br#"{"Authorization":"secret\r\nOther: value"}"#,
        br#"{"Authorization":123}"#,
    ] {
        assert!(headers::parse(bytes).is_err());
    }
    let parsed =
        headers::parse(br#"{"Authorization":"Bearer secret","stream-name":"traces"}"#).unwrap();
    assert_eq!(parsed["authorization"], "Bearer secret");
    assert!(parsed["authorization"].is_sensitive());
    assert!(!format!("{parsed:?}").contains("secret"));
}

#[test]
fn explicit_processor_filters_foreign_spans_and_private_attributes() {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let state = Arc::new(State::default());
    let processor = Processor::new(
        Capture(captured.clone()),
        Resource::builder_empty().build(),
        state.clone(),
    )
    .unwrap();
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::AlwaysOn)
        .with_span_processor(processor)
        .build();
    let tracer = provider.tracer("bochi.explicit");
    let mut span = tracer.start("http.request.handle");
    span.set_attribute(KeyValue::new("http.route", "/api/admin/keys/{id}"));
    span.set_attribute(KeyValue::new(
        "http.request.header.authorization",
        "Bearer secret",
    ));
    // What an outbound call may say of itself: its kind and counts, never where it went.
    span.set_attribute(KeyValue::new("bochi.destination", "codex"));
    span.set_attribute(KeyValue::new("bochi.items", 8_i64));
    span.set_attribute(KeyValue::new("http.request.resend_count", 1_i64));
    span.set_attribute(KeyValue::new("url.full", "https://llm.example.com/v1"));
    span.add_event(
        "private event",
        vec![KeyValue::new("email", "private@example.invalid")],
    );
    span.end();
    provider
        .tracer("foreign.library")
        .start("http.request.handle")
        .end();
    tracer.start("raw https://feed.example/?secret=value").end();
    provider.force_flush().unwrap();
    provider.shutdown().unwrap();
    let captured = captured.lock().unwrap();
    assert_eq!(captured.len(), 1);
    assert_eq!(
        captured[0].attributes,
        vec![
            KeyValue::new("http.route", "/api/admin/keys/{id}"),
            KeyValue::new("bochi.destination", "codex"),
            KeyValue::new("bochi.items", 8_i64),
            KeyValue::new("http.request.resend_count", 1_i64),
        ]
    );
    assert!(captured[0].events.events.is_empty());
    assert_eq!(state.statistics.snapshot().exported, 1);
}

#[test]
fn remote_sampled_flag_cannot_override_local_zero_sampling() {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let state = Arc::new(State::default());
    let processor = Processor::new(
        Capture(captured.clone()),
        Resource::builder_empty().build(),
        state,
    )
    .unwrap();
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::TraceIdRatioBased(0.0))
        .with_span_processor(processor)
        .build();
    let parent = SpanContext::new(
        TraceId::from(42),
        SpanId::from(7),
        TraceFlags::SAMPLED,
        true,
        TraceState::default(),
    );
    let context = Context::new().with_remote_span_context(parent);
    provider
        .tracer("bochi.explicit")
        .start_with_context("http.request.handle", &context)
        .end();
    provider.force_flush().unwrap();
    provider.shutdown().unwrap();
    assert!(captured.lock().unwrap().is_empty());
}

#[tokio::test]
async fn explicit_context_tracks_async_polls_without_leaking_afterwards() {
    use opentelemetry::context::FutureExt;
    let provider = SdkTracerProvider::builder().build();
    let span = provider.tracer("bochi.explicit").start("usage.settle");
    let context = Context::new().with_span(span);
    let expected = context.span().span_context().trace_id().to_string();
    let identity = async {
        tokio::task::yield_now().await;
        bochi_ai_trace_context::current_identity().unwrap()
    }
    .with_context(context)
    .await;
    assert_eq!(identity.trace_id, expected);
    assert!(bochi_ai_trace_context::current_identity().is_none());
    provider.shutdown().unwrap();
}

#[tokio::test]
async fn disabled_http_middleware_does_not_propagate_remote_context() {
    use tower::ServiceExt;
    let app = axum::Router::new()
        .route("/items/{id}", axum::routing::get(|| async { "ok" }))
        .layer(axum::middleware::from_fn_with_state(
            false,
            crate::trace_request,
        ));
    let response = app
        .oneshot(
            axum::http::Request::builder()
                .uri("/items/42?private=value")
                .header(
                    "traceparent",
                    "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01",
                )
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(!response.headers().contains_key("traceparent"));
}

/// An event stream that never sends: only the client hanging up ends it.
struct OpenStream;

impl http_body::Body for OpenStream {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;
    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Pending
    }
}

// The only test here that installs a global provider: it is global to the process.
#[tokio::test]
async fn front_continues_a_trace_others_do_not_and_a_closed_event_stream_is_no_error() {
    use axum::extract::ConnectInfo;
    use std::net::SocketAddr;
    use tower::ServiceExt;
    const TRACE: &str = "0123456789abcdef0123456789abcdef";
    const PARENT: &str = "0123456789abcdef";
    let captured = Arc::new(Mutex::new(Vec::new()));
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::AlwaysOn)
        .with_simple_exporter(Capture(captured.clone()))
        .build();
    opentelemetry::global::set_tracer_provider(provider.clone());
    let events = || async {
        axum::http::Response::builder()
            .header("content-type", "text/event-stream")
            .body(axum::body::Body::new(OpenStream))
            .unwrap()
    };
    let app = axum::Router::new()
        .route("/front", axum::routing::get(|| async { "ok" }))
        .route("/remote", axum::routing::get(|| async { "ok" }))
        .route("/events", axum::routing::get(events))
        .layer(axum::middleware::from_fn_with_state(
            true,
            crate::trace_request,
        ));
    let request = |path: &str, peer: Option<[u8; 4]>| {
        let mut request = axum::http::Request::builder()
            .uri(path)
            .header("traceparent", format!("00-{TRACE}-{PARENT}-01"))
            .body(axum::body::Body::empty())
            .unwrap();
        if let Some(peer) = peer {
            let peer = SocketAddr::from((peer, 40_000));
            request.extensions_mut().insert(ConnectInfo(peer));
        }
        app.clone().oneshot(request)
    };
    let header = |response: &axum::response::Response| {
        response.headers()["traceparent"]
            .to_str()
            .unwrap()
            .to_owned()
    };

    let front = request("/front", Some([127, 0, 0, 1])).await.unwrap();
    assert!(header(&front).starts_with(&format!("00-{TRACE}-")));
    axum::body::to_bytes(front.into_body(), 16).await.unwrap();
    // A client on the network, and a request with no known peer, start their own trace.
    for peer in [Some([192, 0, 2, 10]), None] {
        let remote = request("/remote", peer).await.unwrap();
        assert!(
            !header(&remote).contains(TRACE),
            "a remote peer chose the trace"
        );
        axum::body::to_bytes(remote.into_body(), 16).await.unwrap();
    }
    // The client hangs up on the stream: its span ended with the head and stays successful.
    let stream = request("/events", Some([127, 0, 0, 1])).await.unwrap();
    assert!(stream.headers().contains_key("traceparent"));
    drop(stream);

    provider.force_flush().unwrap();
    let spans = captured.lock().unwrap();
    let route = |route: &str| -> Vec<SpanData> {
        let wanted = KeyValue::new("http.route", route.to_owned());
        spans
            .iter()
            .filter(|s| s.attributes.contains(&wanted))
            .cloned()
            .collect()
    };
    let front = route("/front");
    assert_eq!(front.len(), 1);
    assert_eq!(front[0].parent_span_id.to_string(), PARENT);
    let remote = route("/remote");
    assert_eq!(remote.len(), 2);
    assert!(
        remote
            .iter()
            .all(|s| s.span_context.trace_id().to_string() != TRACE)
    );
    let events = route("/events");
    assert_eq!(events.len(), 1);
    assert!(!matches!(
        events[0].status,
        opentelemetry::trace::Status::Error { .. }
    ));
    assert!(!format!("{:?}", events[0].attributes).contains("error.type"));
}
