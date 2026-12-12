use super::relay;
use crate::{
    Gateway,
    observation::{InFlight, Tokens, Trace},
};
use axum::{body::to_bytes, http::StatusCode};
use bochi_ai_access::Access;
use bochi_ai_accounting::Ledger;
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::Carried;
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
use std::{
    io,
    time::{Duration, Instant},
};

struct Fixture {
    gateway: Gateway,
    ledger: Ledger,
    _dir: tempfile::TempDir,
}
impl Fixture {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&dir.path().join("usage.db"), &[7; 32])
            .await
            .unwrap();
        let access = Access::new(
            store.clone(),
            "relay-test-bootstrap-credential-only",
            "https://gateway.example",
        )
        .unwrap();
        Self {
            gateway: Gateway::new(store.clone(), access, None, None).unwrap(),
            ledger: Ledger::new(store),
            _dir: dir,
        }
    }
    fn flight(&self, id: &str, path: &str) -> InFlight {
        let model = serde_json::from_value(json!({
            "target":"provider:test", "upstream_model":"fixture", "enabled":true, "max_output_tokens":100,
            "input_micros_per_million":1_000_000, "output_micros_per_million":1_000_000, "request_micros":3,
        })).unwrap();
        InFlight {
            trace: Some(Trace {
                _lifetime: self.gateway.capture_work.ticket(),
                content: None,
                gateway: self.gateway.clone(),
                request: id.into(),
                key: "key".into(),
                team: "team".into(),
                alias: "model".into(),
                path: path.into(),
                session_id: None,
                start: Instant::now(),
                account: "account".into(),
                decisions: vec![],
                model,
                estimate: 120,
                reserved: true,
                metered: true,
                upstream_model: "fixture".into(),
                plan: false,
                client: None,
                first_token: None,
                parent: Carried::current(),
            }),
            tokens: Tokens::default(),
            dispatched: false,
            status: 500,
            permit: None,
            upstream: None,
        }
    }
    async fn reserve(&self, id: &str, path: &str) -> InFlight {
        let tx = self.gateway.store.begin_write().await.unwrap();
        self.ledger
            .reserve_in(
                &tx,
                id,
                "key",
                "team",
                120,
                std::array::from_fn(|_| bochi_ai_accounting::Limits {
                    hard: Some(1000),
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        self.flight(id, path)
    }
    async fn receipt(&self, id: &str) -> Value {
        tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Some(r) = self.gateway.store.get("requests", id).await.unwrap() {
                    return r.data;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap()
    }
}
fn upstream(body: impl Into<reqwest::Body>, mime: &str) -> reqwest::Response {
    axum::http::Response::builder()
        .header("content-type", mime)
        .body(body.into())
        .unwrap()
        .into()
}

#[tokio::test]
async fn dropping_unpolled_body_settles_reservation_once() {
    let fixture = Fixture::new().await;
    let path = "/v1/chat/completions";
    let flight = fixture.reserve("abandon", path).await;
    let response = relay(
        upstream("data: [DONE]\n\n", "text/event-stream"),
        flight,
        None,
        None,
    )
    .await;
    drop(response);
    let row = fixture.receipt("abandon").await;
    assert_eq!(row["outcome"], "Interrupted");
    assert_eq!(
        (
            row["spend_micros"].as_i64(),
            row["estimated_charge"].as_bool()
        ),
        (Some(120), Some(true))
    );
    let mut duplicate = fixture.flight("abandon", path);
    duplicate.dispatched = true;
    duplicate.finish("Interrupted").await;
    assert_eq!(
        fixture.gateway.store.list("usage").await.unwrap()[0].data["requests"],
        1
    );
    assert_eq!(fixture.ledger.spent("key", "key").await.unwrap(), 120);
}

const CLAUDE_START: &str = concat!(
    "event: message_start\r\n",
    "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":7,",
    "\"cache_read_input_tokens\":5,\"cache_creation_input_tokens\":2,\"output_tokens\":1}}}\r\n\r\n"
);

#[tokio::test]
async fn cancelled_partial_body_keeps_claude_cache_usage() {
    let fixture = Fixture::new().await;
    let flight = fixture.reserve("cancel", "/v1/messages").await;
    let stream = stream::iter([Ok::<_, io::Error>(Bytes::from_static(
        CLAUDE_START.as_bytes(),
    ))])
    .chain(stream::pending());
    let reply = upstream(reqwest::Body::wrap_stream(stream), "text/event-stream");
    let mut body = relay(reply, flight, None, None)
        .await
        .into_body()
        .into_data_stream();
    assert_eq!(
        body.next().await.unwrap().unwrap().as_ref(),
        CLAUDE_START.as_bytes()
    );
    drop(body);
    let row = fixture.receipt("cancel").await;
    assert_eq!(row["outcome"], "Interrupted");
    assert_eq!(
        (
            row["input_tokens"].as_i64(),
            row["output_tokens"].as_i64(),
            row["cached_tokens"].as_i64()
        ),
        (Some(14), Some(1), Some(5))
    );
    assert_eq!(row["spend_micros"], 120);
}

#[tokio::test]
async fn truncated_stream_fails_and_normal_token_limit_charges_actual_usage() {
    let fixture = Fixture::new().await;
    let flight = fixture.reserve("partial", "/v1/messages").await;
    let delta = "data: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":3}}\n\n";
    let reply = relay(
        upstream(format!("{CLAUDE_START}{delta}"), "text/event-stream"),
        flight,
        None,
        None,
    )
    .await;
    assert_eq!(reply.status(), StatusCode::OK);
    assert!(to_bytes(reply.into_body(), 10000).await.is_err());
    let partial = fixture.receipt("partial").await;
    assert_eq!(partial["outcome"], "Stream interrupted");
    assert_eq!(partial["output_tokens"], 3);
    assert_eq!(partial["spend_micros"], 120);

    let flight = fixture.reserve("complete", "/v1/responses").await;
    let event = "data: {\"type\":\"response.incomplete\",\"response\":{\"incomplete_details\":{\"reason\":\"max_output_tokens\"},\"usage\":{\"input_tokens\":10,\"output_tokens\":7,\"input_tokens_details\":{\"cached_tokens\":4}}}}\n\n";
    let reply = relay(upstream(event, "text/event-stream"), flight, None, None).await;
    assert_eq!(
        to_bytes(reply.into_body(), 10000).await.unwrap().as_ref(),
        event.as_bytes()
    );
    let complete = fixture.receipt("complete").await;
    assert_eq!(complete["outcome"], "Succeeded");
    assert_eq!(complete["cached_tokens"], 4);
    assert_eq!(complete["spend_micros"], 20);
    assert_eq!(complete["estimated_charge"], false);
    assert_eq!(fixture.ledger.spent("team", "team").await.unwrap(), 140);
}

#[tokio::test]
async fn a_plan_served_stream_records_first_token_client_and_upstream_model() {
    let fixture = Fixture::new().await;
    let mut flight = fixture.reserve("plan", "/v1/messages").await;
    let trace = flight.trace.as_mut().unwrap();
    (trace.metered, trace.plan) = (false, true);
    trace.client = Some("claude-cli/2.0.1".into());
    trace.upstream_model = "claude-opus-upstream".into();
    let delta = "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"hi\"}}\n\n";
    let stop = "data: {\"type\":\"message_stop\"}\n\n";
    let body = format!("{CLAUDE_START}{delta}{stop}");
    let reply = relay(upstream(body, "text/event-stream"), flight, None, None).await;
    to_bytes(reply.into_body(), 10000).await.unwrap();
    let row = fixture.receipt("plan").await;
    assert_eq!(row["outcome"], "Succeeded");
    assert_eq!(row["served_by_plan"], true);
    assert_eq!(row["spend_micros"], 0);
    assert_eq!(row["client"], "claude-cli/2.0.1");
    assert_eq!(row["upstream_model"], "claude-opus-upstream");
    assert!(
        row["ttft_ms"]
            .as_u64()
            .is_some_and(|ms| ms <= row["duration_ms"].as_u64().unwrap())
    );
    let usage = &fixture.gateway.store.list("usage").await.unwrap()[0].data;
    assert_eq!(
        (usage["requests"].as_i64(), usage["plan_requests"].as_i64()),
        (Some(1), Some(1))
    );

    // A stream with no output event has no first token.
    let flight = fixture.reserve("empty", "/v1/chat/completions").await;
    let reply = relay(
        upstream("data: [DONE]\n\n", "text/event-stream"),
        flight,
        None,
        None,
    )
    .await;
    to_bytes(reply.into_body(), 10000).await.unwrap();
    let row = fixture.receipt("empty").await;
    assert!(row["ttft_ms"].is_null());
    assert_eq!(row["served_by_plan"], false);
}

#[tokio::test]
async fn malformed_translated_json_is_an_http_error_before_body_delivery() {
    let fixture = Fixture::new().await;
    let flight = fixture.reserve("invalid", "/v1/chat/completions").await;
    let mode = bochi_ai_adapters::prepare(
        "codex",
        "/v1/chat/completions",
        json!({
            "messages":[{"role":"user","content":"test"}]
        }),
        "fixture",
        None,
    )
    .unwrap()
    .reply;
    let reply = relay(
        upstream(
            "data: {\"type\":\"response.created\"}\n\n",
            "text/event-stream",
        ),
        flight,
        Some(mode),
        None,
    )
    .await;
    assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);
    let body: Value =
        serde_json::from_slice(&to_bytes(reply.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(body["error"]["type"], "upstream_error");
    let row = fixture.receipt("invalid").await;
    assert_eq!(row["status"], 502);
    assert_eq!(row["spend_micros"], 120);
}

#[tokio::test]
async fn responses_storage_uses_public_ids_after_translation_and_on_direct_json() {
    let fixture = Fixture::new().await;
    let store = &fixture.gateway.store;
    for (kind, id) in [("keys", "key"), ("teams", "team"), ("models", "model")] {
        store.put(kind, id, json!({}), None).await.unwrap();
    }
    let body = json!({"id":"upstream-id","object":"response","model":"provider-model","status":"completed","output":[],
        "usage":{"input_tokens":4,"output_tokens":2}});
    for direct in [true, false] {
        let mut request = json!({"store":true,"input":"hello"});
        let capture = bochi_ai_continuations::prepare(
            store,
            "team",
            "key",
            "model",
            &mut request,
            false,
            &mut None,
        )
        .await
        .unwrap()
        .unwrap();
        let id = capture.id().to_owned();
        let flight = fixture
            .reserve(
                if direct {
                    "history-json"
                } else {
                    "history-stream"
                },
                "/v1/responses",
            )
            .await;
        let response = if direct {
            relay(
                upstream(body.to_string(), "application/json"),
                flight,
                None,
                Some(capture),
            )
            .await
        } else {
            // Claude emits Messages events. The relay saves the normalized Responses object.
            let request = json!({"input":"hello","stream":true});
            let plan = bochi_ai_adapters::prepare(
                "claude",
                "/v1/responses",
                request,
                "provider-model",
                None,
            )
            .unwrap();
            let events = [
                json!({"type":"message_start","message":{"id":"upstream-id","model":"provider-model","usage":{"input_tokens":4,"output_tokens":0}}}),
                json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}}),
                json!({"type":"message_stop"}),
            ];
            let bytes = events
                .iter()
                .map(|event| format!("data: {event}\n\n"))
                .collect::<String>();
            relay(
                upstream(bytes, "text/event-stream"),
                flight,
                Some(plan.reply),
                Some(capture),
            )
            .await
        };
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 100_000).await.unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(text.contains(&id));
        assert!(!text.contains("upstream-id"));
        let stored = bochi_ai_continuations::get(store, "team", "key", &id)
            .await
            .unwrap();
        assert_eq!(stored.response["model"], "model");
        assert_eq!(stored.response["usage"]["output_tokens"], 2);
    }
}

#[tokio::test]
async fn malformed_json_interrupts_delivery_but_a_no_content_response_is_complete() {
    let fixture = Fixture::new().await;
    let path = "/v1/chat/completions";
    let malformed = fixture.reserve("json-broken", path).await;
    let response = relay(upstream("{", "application/json"), malformed, None, None).await;
    assert!(to_bytes(response.into_body(), 1000).await.is_err());
    let receipt = fixture.receipt("json-broken").await;
    assert_eq!(receipt["outcome"], "Stream interrupted");
    assert_eq!(receipt["estimated_charge"], true);

    let no_content = fixture.reserve("empty", path).await;
    let upstream = axum::http::Response::builder()
        .status(StatusCode::NO_CONTENT)
        .header("content-type", "application/json")
        .body(reqwest::Body::from(""))
        .unwrap()
        .into();
    let response = relay(upstream, no_content, None, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(
        to_bytes(response.into_body(), 1000)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(fixture.receipt("empty").await["outcome"], "Succeeded");
}

#[tokio::test]
async fn antigravity_wrapped_sse_and_eof_without_blank_line_complete_cleanly() {
    let fixture = Fixture::new().await;
    let flight = fixture.reserve("ag", "/v1/chat/completions").await;
    let body = concat!(
        "data: {\"response\":{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hi\"}]}}]}}\n\n",
        "data: {\"response\":{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"!\"}]},\"finishReason\":\"STOP\"}],",
        "\"usageMetadata\":{\"promptTokenCount\":12,\"candidatesTokenCount\":5,\"thoughtsTokenCount\":3,\"cachedContentTokenCount\":4}}}\n"
    );
    let reply = relay(upstream(body, "text/event-stream"), flight, None, None).await;
    assert_eq!(reply.status(), StatusCode::OK);
    to_bytes(reply.into_body(), 10_000).await.unwrap();
    let row = fixture.receipt("ag").await;
    assert_eq!(row["outcome"], "Succeeded");
    assert_eq!(row["input_tokens"], 12);
    assert_eq!(row["output_tokens"], 8);
    assert_eq!(row["cached_tokens"], 4);
    assert_eq!(row["estimated_charge"], false);
    assert!(row["ttft_ms"].as_u64().is_some());

    // A stream ending at EOF without a trailing blank line still observes its final frame.
    let eof_flight = fixture.reserve("eof-done", "/v1/chat/completions").await;
    let reply = relay(
        upstream("data: [DONE]", "text/event-stream"),
        eof_flight,
        None,
        None,
    )
    .await;
    to_bytes(reply.into_body(), 10_000).await.unwrap();
    assert_eq!(fixture.receipt("eof-done").await["outcome"], "Succeeded");
}

#[tokio::test]
async fn jsonl_ndjson_downloads_and_compressed_passthrough_succeed_without_overbilling() {
    let fixture = Fixture::new().await;
    let jsonl_body = "{\"id\":1}\n{\"id\":2}\n";
    for (idx, mime) in [
        "application/jsonl",
        "application/x-ndjson",
        "application/ndjson; charset=utf-8",
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("dl-{idx}");
        let flight = fixture.reserve(&id, "/v1/files/f1/content").await;
        let reply = relay(upstream(jsonl_body, mime), flight, None, None).await;
        assert_eq!(reply.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(reply.into_body(), 4096).await.unwrap().as_ref(),
            jsonl_body.as_bytes()
        );
        let row = fixture.receipt(&id).await;
        assert_eq!(row["outcome"], "Succeeded", "{mime}");
        assert_eq!(row["estimated_charge"], false, "{mime}");
        assert_eq!(row["spend_micros"], 3, "{mime}");
    }

    // Compressed non-JSON bytes under application/json must relay intact with content-encoding preserved.
    let raw_gzip: &[u8] = b"\x1f\x8b\x08\x00not-plain-json";
    let flight = fixture.reserve("gzip-dl", "/v1/files/f1/content").await;
    let compressed_reply = axum::http::Response::builder()
        .header("content-type", "application/json")
        .header("content-encoding", "gzip")
        .body(reqwest::Body::from(raw_gzip))
        .unwrap()
        .into();
    let reply = relay(compressed_reply, flight, None, None).await;
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(
        reply
            .headers()
            .get("content-encoding")
            .and_then(|v| v.to_str().ok()),
        Some("gzip")
    );
    assert_eq!(
        to_bytes(reply.into_body(), 4096).await.unwrap().as_ref(),
        raw_gzip
    );
    let row = fixture.receipt("gzip-dl").await;
    assert_eq!(row["outcome"], "Succeeded");
    assert_eq!(row["estimated_charge"], false);

    // Succeeded non-token inference endpoints (audio/images) settle to request_micros, not estimate.
    let audio_flight = fixture
        .reserve("audio-ok", "/v1/audio/transcriptions")
        .await;
    let reply = relay(
        upstream(r#"{"text":"hello"}"#, "application/json"),
        audio_flight,
        None,
        None,
    )
    .await;
    assert_eq!(reply.status(), StatusCode::OK);
    to_bytes(reply.into_body(), 4096).await.unwrap();
    let row = fixture.receipt("audio-ok").await;
    assert_eq!(row["outcome"], "Succeeded");
    assert_eq!(row["estimated_charge"], false);
    assert_eq!(row["spend_micros"], 3);
}

/// What the gateway seam test exports: every finished span, in order.
#[derive(Clone, Debug)]
struct Exported(std::sync::Arc<std::sync::Mutex<Vec<opentelemetry_sdk::trace::SpanData>>>);

impl opentelemetry_sdk::trace::SpanExporter for Exported {
    async fn export(
        &self,
        spans: Vec<opentelemetry_sdk::trace::SpanData>,
    ) -> opentelemetry_sdk::error::OTelSdkResult {
        self.0.lock().unwrap().extend(spans);
        Ok(())
    }
}

fn attribute(span: &opentelemetry_sdk::trace::SpanData, key: &str) -> Option<String> {
    span.attributes
        .iter()
        .find(|kv| kv.key.as_str() == key)
        .map(|kv| kv.value.to_string())
}

/// A plain HTTP upstream: `fail` answers 503; `served` streams one event, waits for `release`,
/// then ends; `hung` streams one event and never ends.
async fn model_upstream(release: std::sync::Arc<tokio::sync::Notify>) -> String {
    use axum::routing::post;
    let event = || {
        Ok::<_, io::Error>(Bytes::from_static(
            b"data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n",
        ))
    };
    let sse = |body: axum::body::Body| {
        axum::http::Response::builder()
            .header("content-type", "text/event-stream")
            .body(body)
            .unwrap()
    };
    let app = axum::Router::new()
        .route("/fail", post(|| async { StatusCode::SERVICE_UNAVAILABLE }))
        .route(
            "/served",
            post(move || async move {
                let body = async_stream::stream! {
                    yield event();
                    release.notified().await;
                    yield Ok(Bytes::from_static(b"data: [DONE]\n\n"));
                };
                sse(axum::body::Body::from_stream(body))
            }),
        )
        .route(
            "/hung",
            post(move || async move {
                let body = stream::iter([event()]).chain(stream::pending());
                sse(axum::body::Body::from_stream(body))
            }),
        );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

/// The gateway's work for one request, as `forward::send` does it: a refused attempt finishes
/// its span, the attempt that serves hands its open span to the flight, and the relay streams.
async fn serve_after_failover(
    fixture: &Fixture,
    upstream: &str,
    mode: &str,
) -> axum::response::Response {
    let path = "/v1/chat/completions";
    let client = reqwest::Client::new();
    let attempt = |route: &str, resends| {
        let send = client.post(format!("{upstream}/{route}"));
        crate::forward::send_attempt(send, "compatible", "fixture", path, path, None, resends)
    };
    let (refused, reply) = attempt("fail", 0).await;
    assert_eq!(reply.unwrap().status(), StatusCode::SERVICE_UNAVAILABLE);
    refused.finish(Some("upstream answered with a retryable status"));
    let (serving, reply) = attempt(mode, 1).await;
    let mut flight = fixture.reserve(mode, path).await;
    flight.upstream = Some(serving);
    relay(reply.unwrap(), flight, None, None).await
}

// One test: the tracer provider is global to the process; spans are told apart by trace.
#[tokio::test]
async fn a_served_attempt_spans_its_stream_and_a_dropped_one_is_cancelled() {
    use axum::{body::Body, routing::post};
    use opentelemetry::trace::{SpanId, TraceId};
    use opentelemetry_sdk::trace::{Sampler, SdkTracerProvider, SpanData};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;

    let exported = Arc::new(Mutex::new(Vec::new()));
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::AlwaysOn)
        .with_simple_exporter(Exported(exported.clone()))
        .build();
    opentelemetry::global::set_tracer_provider(provider.clone());
    let fixture = Arc::new(Fixture::new().await);
    let release = Arc::new(tokio::sync::Notify::new());
    let upstream = Arc::new(model_upstream(release.clone()).await);
    let route = |mode: &'static str| {
        let (fixture, upstream) = (fixture.clone(), upstream.clone());
        post(move || async move { serve_after_failover(&fixture, &upstream, mode).await })
    };
    let app = axum::Router::new()
        .route("/served", route("served"))
        .route("/hung", route("hung"))
        .layer(axum::middleware::from_fn_with_state(
            true,
            bochi_ai_telemetry::trace_request,
        ));
    let call = |uri: &str| {
        let request = axum::http::Request::post(uri).body(Body::empty()).unwrap();
        app.clone().oneshot(request)
    };
    let spans = |name: &str| -> Vec<SpanData> {
        let all = exported.lock().unwrap();
        all.iter().filter(|s| s.name == name).cloned().collect()
    };
    let request_span = |route: &str| {
        let found = spans(bochi_ai_telemetry::REQUEST_SPAN);
        let span = found
            .iter()
            .find(|s| attribute(s, "http.route").as_deref() == Some(route));
        span.map(|s| (s.span_context.trace_id(), s.span_context.span_id()))
    };
    let in_trace = |name: &str, trace: TraceId| -> Vec<SpanData> {
        let found = spans(name);
        found
            .into_iter()
            .filter(|s| s.span_context.trace_id() == trace)
            .collect()
    };

    // Served: the serving attempt is still open after the first event reaches the client.
    let mut body = call("/served")
        .await
        .unwrap()
        .into_body()
        .into_data_stream();
    assert!(body.next().await.unwrap().unwrap().starts_with(b"data:"));
    let open = spans("model.chat")
        .into_iter()
        .filter(|s| attribute(s, "http.request.resend_count").is_some());
    assert_eq!(
        open.count(),
        0,
        "the serving attempt ended before its stream"
    );
    release.notify_one();
    while body.next().await.is_some() {}
    drop(body);

    // Hung: the client reads one event and hangs up.
    let mut body = call("/hung").await.unwrap().into_body().into_data_stream();
    assert!(body.next().await.unwrap().unwrap().starts_with(b"data:"));
    drop(body);

    let settled = |route| -> Option<(TraceId, SpanId)> {
        let (trace, request) = request_span(route)?;
        (in_trace("usage.settle", trace).len() == 1).then_some((trace, request))
    };
    let (served, hung) = tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            if let (Some(served), Some(hung)) = (settled("/served"), settled("/hung")) {
                return (served, hung);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("both requests settle as spans of their own traces");
    for ((trace, request), serving_error) in [(served, None), (hung, Some("operation.cancelled"))] {
        let attempts = in_trace("model.chat", trace);
        assert_eq!(attempts.len(), 2, "one finished span per attempt");
        assert!(attempts.iter().all(|s| s.parent_span_id == request));
        let (refused, serving) = (&attempts[0], &attempts[1]);
        assert_eq!(
            attribute(refused, "http.response.status_code").as_deref(),
            Some("503")
        );
        assert!(attribute(refused, "error.type").is_some());
        assert_eq!(
            attribute(serving, "http.request.resend_count").as_deref(),
            Some("1")
        );
        assert_eq!(attribute(serving, "error.type").as_deref(), serving_error);
        let settle = &in_trace("usage.settle", trace)[0];
        assert_eq!(settle.parent_span_id, request);
    }
}
