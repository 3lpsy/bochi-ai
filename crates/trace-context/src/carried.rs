use std::future::Future;

use opentelemetry::Context;
use opentelemetry::context::{FutureExt, WithContext};
use tracing::Instrument;
use tracing::instrument::Instrumented;

/// The trace context and `tracing` span of the task that took it, kept for work that runs after
/// the task moved on: a spawned settlement, a queued write, a socket served after its upgrade.
#[derive(Clone, Debug)]
pub struct Carried {
    context: Context,
    local: tracing::Span,
}

impl Carried {
    /// Takes the current context for `run`.
    pub fn current() -> Self {
        Self {
            context: Context::current(),
            local: tracing::Span::current(),
        }
    }

    /// Runs a future in the carried context, so its spans and log lines stay in that trace.
    pub fn run<F: Future>(&self, future: F) -> Instrumented<WithContext<F>> {
        future
            .with_context(self.context.clone())
            .instrument(self.local.clone())
    }
}
