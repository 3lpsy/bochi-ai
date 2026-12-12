use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;

use opentelemetry::context::FutureExt;
use opentelemetry::trace::{SpanKind, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue, global};
use tracing::Instrument;

use crate::closing::Completion;
use crate::note::{TEAM_ATTRIBUTE, is_plain_id};
use crate::operation::{DESTINATIONS, Operation, SCOPE};
use crate::outbound::{DESTINATION_ATTRIBUTE, ITEMS_ATTRIBUTE, MAX_ITEMS, Noted, NotedHandle};
use crate::statements::count_statements;

/// The upstream model a call asked, as the provider names it.
pub const MODEL_ATTRIBUTE: &str = "gen_ai.request.model";
/// The worker job a unit ran for.
pub const JOB_ATTRIBUTE: &str = "bochi.job";

/// One traced unit of work: a span named by its `Operation`, with at most the attributes
/// below. A value that is not a plain id or name is left out.
#[derive(Debug, Clone)]
pub struct Unit {
    operation: Operation,
    attributes: Vec<KeyValue>,
    /// The kind of service an outbound unit calls.
    destination: Option<&'static str>,
    /// What the unit's log lines carry besides `op`.
    team_id: Option<String>,
    model: Option<String>,
    run_id: Option<String>,
}

/// A model's name: what a plain id allows plus `/` and `:`, as registries write them.
fn is_model_name(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/:".contains(&byte))
}

impl Unit {
    pub fn new(operation: Operation) -> Self {
        Self {
            operation,
            attributes: Vec::new(),
            destination: operation.destination(),
            team_id: None,
            model: None,
            run_id: None,
        }
    }

    fn with(mut self, key: &'static str, value: &str, is_allowed: bool) -> Self {
        if is_allowed {
            self.attributes.push(KeyValue::new(key, value.to_owned()));
        }
        self
    }

    pub fn with_model(mut self, model: &str) -> Self {
        let is_allowed = is_model_name(model);
        if is_allowed {
            self.model = Some(model.to_owned());
        }
        self.with(MODEL_ATTRIBUTE, model, is_allowed)
    }

    pub fn with_team(mut self, team_id: &str) -> Self {
        let is_allowed = is_plain_id(team_id);
        if is_allowed {
            self.team_id = Some(team_id.to_owned());
        }
        self.with(TEAM_ATTRIBUTE, team_id, is_allowed)
    }

    /// Names the kind of provider an outbound unit calls (`compatible`, `codex`, ...). A kind
    /// outside the fixed list is left out.
    pub fn with_destination(mut self, kind: &str) -> Self {
        if self.operation.is_outbound()
            && let Some(known) = DESTINATIONS.iter().find(|known| **known == kind)
        {
            self.destination = Some(known);
        }
        self
    }

    pub fn with_job(self, job: &'static str) -> Self {
        self.with(JOB_ATTRIBUTE, job, is_plain_id(job))
    }

    /// Names one run of background work on its log lines (`run_id`), so they can be found
    /// together with trace export off. It rides on no span.
    pub fn with_run(mut self, run_id: &str) -> Self {
        if is_plain_id(run_id) {
            self.run_id = Some(run_id.to_owned());
        }
        self
    }

    /// How many things the unit carries, such as the accounts of one monitor pass.
    pub fn with_items(mut self, count: usize) -> Self {
        let count = i64::try_from(count).unwrap_or(MAX_ITEMS).min(MAX_ITEMS);
        self.attributes.push(KeyValue::new(ITEMS_ATTRIBUTE, count));
        self
    }

    /// The `tracing` span every line inside the unit inherits its fields from.
    fn local_span(&self, context: &Context) -> tracing::Span {
        let local = tracing::info_span!(
            "operation",
            op = self.operation.name(),
            trace_id = tracing::field::Empty,
            run_id = tracing::field::Empty,
            team_id = tracing::field::Empty,
            model = tracing::field::Empty,
        );
        let span = context.span();
        let ids = span.span_context();
        if ids.is_valid() {
            local.record("trace_id", ids.trace_id().to_string().as_str());
        }
        if let Some(run_id) = &self.run_id {
            local.record("run_id", run_id.as_str());
        }
        if let Some(team_id) = &self.team_id {
            local.record("team_id", team_id.as_str());
        }
        if let Some(model) = &self.model {
            local.record("model", model.as_str());
        }
        local
    }

    pub(crate) fn start(&self) -> Completion {
        let tracer = global::tracer(SCOPE);
        let kind = if self.operation.is_outbound() {
            SpanKind::Client
        } else {
            SpanKind::Internal
        };
        let mut attributes = self.attributes.clone();
        if let Some(destination) = self.destination {
            attributes.push(KeyValue::new(DESTINATION_ATTRIBUTE, destination));
        }
        let span = tracer
            .span_builder(self.operation.name())
            .with_kind(kind)
            .with_attributes(attributes)
            .start(&tracer);
        let mut context = Context::current_with_span(span);
        let noted = self
            .operation
            .is_outbound()
            .then(|| Arc::new(Noted::default()));
        if let Some(noted) = &noted {
            context = context.with_value(NotedHandle(Arc::clone(noted)));
        }
        let local = self.local_span(&context);
        Completion::new(self.operation, self.destination, context, local, noted)
    }

    /// Runs a unit that cannot fail. The work is boxed at once: wrapped by value, a large
    /// future would be carried several times over in its caller's.
    pub fn run<F: Future>(self, future: F) -> impl Future<Output = F::Output> {
        let future = Box::pin(future);
        async move {
            let completion = self.start();
            let counted = count_statements(future).with_context(completion.context.clone());
            let (output, db) = counted.instrument(completion.local.clone()).await;
            completion.finish(None, db);
            output
        }
    }

    /// Runs a unit whose `Err` marks the span failed and is said on the unit's line. Boxed
    /// as `run` boxes.
    pub fn run_result<F, T, E>(self, future: F) -> impl Future<Output = Result<T, E>>
    where
        F: Future<Output = Result<T, E>>,
        E: Display,
    {
        let future = Box::pin(future);
        async move {
            let completion = self.start();
            let counted = count_statements(future).with_context(completion.context.clone());
            let (result, db) = counted.instrument(completion.local.clone()).await;
            // The alternate form keeps the causes of an error type that prints them.
            let error = result.as_ref().err().map(|error| format!("{error:#}"));
            completion.finish(error.as_deref(), db);
            result
        }
    }
}

/// A span around a unit that cannot fail.
pub fn operation<F: Future>(name: Operation, future: F) -> impl Future<Output = F::Output> {
    Unit::new(name).run(future)
}

/// A span around a unit; `Err` marks it failed.
pub fn operation_result<F, T, E>(name: Operation, future: F) -> impl Future<Output = Result<T, E>>
where
    F: Future<Output = Result<T, E>>,
    E: Display,
{
    Unit::new(name).run_result(future)
}

/// Keeps the current trace context, and the log span that carries its ids, on a future that
/// is spawned or polled elsewhere.
pub fn in_current_context<F: Future>(future: F) -> impl Future<Output = F::Output> {
    crate::Carried::current().run(future)
}
