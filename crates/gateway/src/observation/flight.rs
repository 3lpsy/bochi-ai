use super::{Tokens, Trace};
use crate::limits::Permit;
use bochi_ai_trace_context::OpenUnit;

pub(crate) struct InFlight {
    pub trace: Option<Trace>,
    pub status: u16,
    pub tokens: Tokens,
    pub dispatched: bool,
    pub permit: Option<Permit>,
    /// The upstream call that serves the reply; its span lasts until the reply ends.
    pub upstream: Option<OpenUnit>,
}
impl InFlight {
    pub fn content(&mut self) -> Option<&mut crate::capture::Exchange> {
        self.trace.as_mut()?.content.as_mut()
    }
    pub fn note_first_token(&mut self, at: Option<std::time::Instant>) {
        if let Some(t) = self.trace.as_mut() {
            t.first_token = t.first_token.or(at);
        }
    }
    /// Settle a WebSocket turn before its terminal frame becomes visible to the client.
    pub async fn settle_before_delivery(&mut self, outcome: &'static str) -> Option<Trace> {
        self.permit.take();
        let trace = self.trace.take()?;
        let (status, tokens, dispatched) = (self.status, self.tokens, self.dispatched);
        tokio::spawn(async move {
            trace.account(status, outcome, tokens, dispatched).await;
            trace
        })
        .await
        .ok()
    }
    /// Ends the upstream call's span by the outcome; an interrupted reply was cancelled. A
    /// refusal relayed whole is an answer: its closing line warns of the status.
    fn end_upstream(&mut self, outcome: &str) {
        if let Some(unit) = self.upstream.take() {
            match outcome {
                "Succeeded" | "Upstream error" => unit.finish(None),
                "Interrupted" => drop(unit),
                failed => unit.finish(Some(failed)),
            }
        }
    }
    pub async fn finish(&mut self, outcome: &str) {
        self.permit.take();
        self.end_upstream(outcome);
        if let Some(t) = self.trace.take() {
            let outcome = outcome.to_owned();
            let (status, tokens, dispatched) = (self.status, self.tokens, self.dispatched);
            // Completing the client future can be cancelled while SQLite is waiting for a writer.
            let _ = tokio::spawn(async move {
                t.finish(status, &outcome, tokens, dispatched).await;
            })
            .await;
        }
    }
}
impl Drop for InFlight {
    fn drop(&mut self) {
        if let Some(t) = self.trace.take() {
            let (status, tokens, dispatched) = (self.status, self.tokens, self.dispatched);
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                rt.spawn(async move {
                    t.finish(status, "Interrupted", tokens, dispatched).await;
                });
            }
        }
    }
}
