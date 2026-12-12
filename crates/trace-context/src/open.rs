use std::future::Future;

use opentelemetry::context::FutureExt;
use tracing::Instrument;

use crate::closing::Completion;
use crate::statements::Statements;
use crate::unit::Unit;

/// A unit whose end is not one future's: a streamed reply or a socket. It ends when
/// `finish` is called, and is marked cancelled when dropped before then.
pub struct OpenUnit(Completion);

impl Unit {
    /// Starts the unit's span now, under the current one.
    pub fn open(self) -> OpenUnit {
        OpenUnit(self.start())
    }
}

impl OpenUnit {
    /// Runs part of the unit's work inside its span and log fields.
    pub fn within<F: Future>(&self, future: F) -> impl Future<Output = F::Output> {
        future
            .with_context(self.0.context.clone())
            .instrument(self.0.local.clone())
    }

    /// Ends the unit; `error` marks it failed and is said on its line.
    pub fn finish(self, error: Option<&str>) {
        self.0.finish(error, Statements::default());
    }
}
