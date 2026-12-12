use axum::extract::{MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::Response;
use bochi_ai_trace_context::{count_statements, note_statements};
use std::time::Instant;
use tracing::Instrument;

/// What the request log is told at start: `log.slow_request_ms`, 0 for never.
#[derive(Debug, Clone, Copy)]
pub struct RequestLog {
    pub slow_request_ms: u64,
}

/// One span and one line per request. Every line logged while it is answered carries the
/// route and, with trace export on, the trace id; the guards add who asks and for which team.
/// The route is the template, never the path as sent: a mistyped URL can hold anything.
/// A request slower to its response headers than the threshold is warned about.
pub async fn log_requests(
    State(settings): State<RequestLog>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let span = tracing::info_span!(
        "request",
        %method,
        route = %route,
        trace_id = tracing::field::Empty,
        user_id = tracing::field::Empty,
        team_id = tracing::field::Empty,
    );
    if let Some(identity) = bochi_ai_trace_context::current_identity() {
        span.record("trace_id", identity.trace_id.as_str());
    }
    let started = Instant::now();
    let answered = async {
        // Counts and time only: enough to tell a slow handler from a slow database.
        let (response, db) = count_statements(next.run(request)).await;
        let status = response.status().as_u16();
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (db_statements, db_ms) = (db.count, db.elapsed_ms());
        note_statements(db);
        if method.is_safe() {
            tracing::debug!(status, elapsed_ms, db_statements, db_ms, "request");
        } else {
            tracing::info!(status, elapsed_ms, db_statements, db_ms, "request");
        }
        let slow_request_ms = settings.slow_request_ms;
        if slow_request_ms > 0 && elapsed_ms >= slow_request_ms {
            tracing::warn!(
                status,
                elapsed_ms,
                db_statements,
                db_ms,
                slow_request_ms,
                "slow request"
            );
        }
        response
    };
    answered.instrument(span).await
}
