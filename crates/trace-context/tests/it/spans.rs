use std::sync::{Arc, Mutex};
use std::time::Duration;

use bochi_ai_trace_context::{Operation, Unit, database_query, note_status, operation_result};
use opentelemetry::{global, trace::Status};
use opentelemetry_sdk::{
    error::OTelSdkResult,
    trace::{Sampler, SdkTracerProvider, SpanData, SpanExporter},
};

#[derive(Clone, Debug)]
struct Capture(Arc<Mutex<Vec<SpanData>>>);

impl SpanExporter for Capture {
    async fn export(&self, spans: Vec<SpanData>) -> OTelSdkResult {
        self.0.lock().unwrap().extend(spans);
        Ok(())
    }
}

fn attribute(span: &SpanData, key: &str) -> Option<String> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == key)
        .map(|attribute| attribute.value.to_string())
}

// One test: the provider is global to the process.
#[tokio::test]
async fn units_end_as_their_work_did_and_name_only_checked_values() {
    let spans = Arc::new(Mutex::new(Vec::new()));
    let provider = SdkTracerProvider::builder()
        .with_sampler(Sampler::AlwaysOn)
        .with_simple_exporter(Capture(spans.clone()))
        .build();
    global::set_tracer_provider(provider.clone());

    let streamed = Unit::new(Operation::ModelChat)
        .with_destination("compatible")
        .with_model("qwen3:32b")
        .with_team("Bearer sk-secret")
        .open();
    streamed
        .within(async {
            note_status(200);
            database_query(Duration::from_millis(1));
        })
        .await;
    // A client that hangs up drops the reply, and the call with it.
    drop(streamed);
    Unit::new(Operation::ModelEmbeddings)
        .with_destination("a.host.example")
        .open()
        .finish(Some("Upstream error"));
    let failed: Result<(), &str> =
        operation_result(Operation::UsageSettle, async { Err("no") }).await;
    assert!(failed.is_err());

    provider.force_flush().unwrap();
    let spans = spans.lock().unwrap();
    let named = |name: &str| spans.iter().find(|span| span.name == name).unwrap();
    let chat = named("model.chat");
    assert_eq!(
        attribute(chat, "bochi.destination").as_deref(),
        Some("compatible")
    );
    assert_eq!(
        attribute(chat, "gen_ai.request.model").as_deref(),
        Some("qwen3:32b")
    );
    assert_eq!(
        attribute(chat, "http.response.status_code").as_deref(),
        Some("200")
    );
    assert_eq!(
        attribute(chat, "error.type").as_deref(),
        Some("operation.cancelled")
    );
    assert!(attribute(chat, "bochi.team_id").is_none());
    let query = named("database.query");
    assert_eq!(query.parent_span_id, chat.span_context.span_id());
    let embeddings = named("model.embeddings");
    assert!(attribute(embeddings, "bochi.destination").is_none());
    assert!(matches!(embeddings.status, Status::Error { .. }));
    assert_eq!(
        attribute(embeddings, "error.type").as_deref(),
        Some("operation.failed")
    );
    let settle = named("usage.settle");
    assert!(matches!(settle.status, Status::Error { .. }));
    assert!(!format!("{spans:?}").contains("sk-secret"));
}
