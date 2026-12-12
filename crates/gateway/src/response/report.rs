use super::events::Reading;
use crate::observation::InFlight;
use axum::{
    Json,
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::json;
use std::sync::{Arc, Mutex, MutexGuard};

pub(super) struct Report {
    pub(super) flight: Option<InFlight>,
    pub(super) reading: Arc<Mutex<Reading>>,
    pub(super) success: bool,
    pub(super) delivered_terminal: bool,
}
impl Report {
    pub(super) fn reading(&self) -> MutexGuard<'_, Reading> {
        self.reading.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub(super) async fn record(&mut self, bytes: &[u8]) {
        if let Some(log) = self.flight.as_mut().and_then(InFlight::content) {
            log.response.append(bytes).await;
        }
    }
    pub(super) async fn record_stream(&mut self, bytes: &[u8]) {
        if let Some(log) = self.flight.as_mut().and_then(InFlight::content) {
            log.response.append_streaming(bytes).await;
        }
    }

    pub(super) async fn fail(
        &mut self,
        code: StatusCode,
        outcome: &str,
        message: &str,
        id: &str,
    ) -> Response {
        let body = json!({"error":{"message": message, "type":"upstream_error"}});
        if let Some(log) = self.flight.as_mut().and_then(InFlight::content) {
            log.response.append(body.to_string().as_bytes()).await;
            log.response_complete = true;
        }
        self.finish(outcome, Some(code.as_u16())).await;
        let mut response = (code, Json(body)).into_response();
        headers(
            &mut response,
            &HeaderMap::new(),
            "application/json",
            id,
            false,
        );
        response
    }

    pub(super) async fn finish(&mut self, outcome: &str, status: Option<u16>) {
        if let Some(mut f) = self.flight.take() {
            let (tokens, first_token) = {
                let r = self.reading();
                (r.tokens, r.first_token)
            };
            f.tokens = tokens;
            f.note_first_token(first_token);
            if let Some(s) = status {
                f.status = s;
            }
            f.finish(outcome).await;
        }
    }
}
impl Drop for Report {
    fn drop(&mut self) {
        if let Some(mut f) = self.flight.take() {
            let r = self.reading();
            f.tokens = r.tokens;
            f.note_first_token(r.first_token);
            if !self.delivered_terminal
                && let Some(log) = f.content()
            {
                log.response.truncated = true;
                log.response
                    .note
                    .get_or_insert("Client disconnected before response completion");
            }
            let outcome = if !self.success {
                "Upstream error"
            } else if r.failed {
                "Stream interrupted"
            } else if self.delivered_terminal {
                "Succeeded"
            } else {
                "Interrupted"
            };
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                rt.spawn(async move {
                    f.finish(outcome).await;
                });
            }
        }
    }
}

pub(super) fn headers(
    response: &mut Response,
    upstream: &HeaderMap,
    mime: &str,
    id: &str,
    preserve_encoding: bool,
) {
    for name in [
        "content-disposition",
        "retry-after",
        "x-ratelimit-remaining-requests",
        "x-ratelimit-remaining-tokens",
    ] {
        if let Some(v) = upstream.get(name) {
            response.headers_mut().insert(name, v.clone());
        }
    }
    if preserve_encoding {
        for v in upstream.get_all("content-encoding") {
            if !v.as_bytes().eq_ignore_ascii_case(b"identity") {
                response.headers_mut().append("content-encoding", v.clone());
            }
        }
    }
    if let Ok(v) = HeaderValue::from_str(mime) {
        response.headers_mut().insert("content-type", v);
    }
    if let Ok(v) = HeaderValue::from_str(id) {
        response.headers_mut().insert("x-request-id", v);
    }
}
