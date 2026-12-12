use std::time::Duration;

use http::{HeaderMap, HeaderValue};
use opentelemetry::trace::TraceContextExt;

use crate::{
    Operation, Unit, current_identity, is_plain_id, operation_result, parent, parse_parent,
    set_slow_query_threshold, slow_query_threshold,
};

const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

#[test]
fn a_traceparent_is_taken_only_whole_lowercase_and_once() {
    let context = parse_parent(PARENT).unwrap();
    assert_eq!(
        context.trace_id().to_string(),
        "0af7651916cd43dd8448eb211c80319c"
    );
    assert!(context.is_sampled() && context.is_remote());
    for refused in [
        "",
        "01-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
        "00-0AF7651916CD43DD8448EB211C80319C-b7ad6b7169203331-01",
        "00-00000000000000000000000000000000-b7ad6b7169203331-01",
        "00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01-extra",
    ] {
        assert!(parse_parent(refused).is_none(), "{refused}");
    }

    let mut headers = HeaderMap::new();
    headers.append("traceparent", HeaderValue::from_static(PARENT));
    assert!(parent(&headers).span().span_context().is_valid());
    // Two parents are no parent: nothing says which one is the caller's.
    headers.append("traceparent", HeaderValue::from_static(PARENT));
    assert!(!parent(&headers).span().span_context().is_valid());
}

#[test]
fn every_operation_has_its_own_dotted_name() {
    let mut names: Vec<&str> = Operation::ALL.iter().map(|op| op.name()).collect();
    assert!(names.iter().all(|name| name.contains('.')));
    assert!(names.iter().all(|name| Operation::is_name(name)));
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Operation::ALL.len());
    assert!(!Operation::is_name("POST /v1/chat/completions"));
}

#[test]
fn only_plain_ids_may_ride_on_a_span() {
    assert!(is_plain_id("7f3a9c1e-0000-4000-8000-000000000001"));
    assert!(!is_plain_id(""));
    assert!(!is_plain_id("Bearer sk-secret"));
    assert!(!is_plain_id(&"a".repeat(129)));
}

#[tokio::test]
async fn a_unit_returns_what_its_future_does_with_no_provider_installed() {
    let unit = Unit::new(Operation::ModelChat)
        .with_model("local/model:q4")
        .with_model("not a model name")
        .with_team("team-1")
        .with_destination("compatible");
    assert_eq!(unit.run(async { 7 }).await, 7);
    let failed: Result<(), &str> =
        operation_result(Operation::UsageSettle, async { Err("no") }).await;
    assert_eq!(failed, Err("no"));
    // Without a provider there is no trace to name on a log line.
    assert_eq!(current_identity(), None);
}

#[test]
fn the_slow_query_threshold_is_one_setting_for_the_process() {
    set_slow_query_threshold(Duration::from_millis(350));
    assert_eq!(slow_query_threshold(), Duration::from_millis(350));
    // No span is current, so this is only the warning's path.
    crate::database_query(Duration::from_millis(400));
}

#[test]
fn only_calls_that_leave_the_process_name_a_destination_kind() {
    for operation in Operation::ALL {
        let name = operation.name();
        let outbound = ["model.", "provider.", "oauth.", "oidc."]
            .iter()
            .any(|prefix| name.starts_with(prefix));
        assert_eq!(operation.is_outbound(), outbound, "{name}");
        let fixed = name.starts_with("oidc.").then_some("openid");
        assert_eq!(operation.destination(), fixed, "{name}");
    }
}

#[test]
fn an_inference_path_names_the_kind_of_model_call() {
    for (path, operation) in [
        ("/v1/chat/completions", Operation::ModelChat),
        ("/v1/messages", Operation::ModelChat),
        (
            "/v1beta/models/gemini:streamGenerateContent",
            Operation::ModelChat,
        ),
        ("/v1/responses", Operation::ModelResponses),
        ("/v1/embeddings", Operation::ModelEmbeddings),
        (
            "/v1beta/models/gemini:embedContent",
            Operation::ModelEmbeddings,
        ),
        ("/v1/audio/speech", Operation::ModelRequest),
    ] {
        assert_eq!(Operation::for_model_path(path), operation, "{path}");
    }
}

#[tokio::test]
async fn an_open_unit_runs_its_work_and_ends_once() {
    let open = Unit::new(Operation::ModelChat)
        .with_destination("codex")
        .with_model("gpt-5")
        .open();
    assert_eq!(open.within(async { 3 }).await, 3);
    open.finish(None);
    // Dropping an unfinished unit is its cancellation, not a panic.
    drop(Unit::new(Operation::GatewaySocket).open());
}

#[tokio::test]
async fn outbound_notes_are_harmless_with_no_provider_installed() {
    let unit = Unit::new(Operation::ModelChat).with_items(8);
    let answered = unit.run(async {
        crate::note_status(200);
        crate::note_resends(2);
        "ok"
    });
    assert_eq!(answered.await, "ok");
}

#[tokio::test]
async fn statements_are_counted_for_the_scope_they_ran_in_and_for_the_one_around_it() {
    // Outside any scope a statement is counted nowhere.
    crate::database_query(Duration::from_millis(1));
    let (inner, outer) = crate::count_statements(async {
        crate::database_query(Duration::from_millis(2));
        let ((), inner) = crate::count_statements(async {
            crate::database_query(Duration::from_millis(3));
            tokio::task::yield_now().await;
            crate::database_query(Duration::from_millis(4));
        })
        .await;
        inner
    })
    .await;
    assert_eq!((inner.count, inner.elapsed_ms()), (2, 7));
    assert_eq!((outer.count, outer.elapsed_ms()), (3, 9));
}

#[derive(Clone, Default)]
struct Lines(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_refused_outbound_call_is_one_warning_with_its_kind_and_no_secret() {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let unit = Unit::new(Operation::ModelChat)
        .with_destination("codex")
        .with_model("gpt-5")
        .with_team("team-1");
    let refused: Result<(), &str> = unit
        .run_result(async {
            crate::note_peer(
                "models.example:8443",
                Some("/v1/chat/completions?key=sk-secret"),
            );
            crate::note_status(429);
            Err("the upstream answered 429")
        })
        .await;
    assert!(refused.is_err());
    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let said: Vec<&str> = text.lines().collect();
    let [line] = &said[..] else {
        panic!("one call is one line: {text}");
    };
    assert!(
        line.contains("WARN") && line.contains("outbound call failed"),
        "{line}"
    );
    for field in [
        "op=\"model.chat\"",
        "team_id=\"team-1\"",
        "model=\"gpt-5\"",
        "status=429",
    ] {
        assert!(line.contains(field), "{field} in {line}");
    }
    assert!(
        line.contains("destination=\"codex\"") || line.contains("destination=codex"),
        "{line}"
    );
    assert!(!line.contains("sk-secret"), "{line}");
}
