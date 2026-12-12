use super::{
    frames::{Frames, lane},
    session::Session,
};
use crate::{Failure, capture::Exchange};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use serde_json::Value;

const MAX_OUTPUT_ITEMS: usize = 1024;

pub(super) fn error_status(event: &Value) -> u16 {
    if let Some(status) = event["status"].as_u64().and_then(|n| u16::try_from(n).ok()) {
        return status;
    }
    let err_type = event.pointer("/error/type").and_then(Value::as_str);
    let err_code = event
        .pointer("/error/code")
        .or_else(|| event.pointer("/response/error/code"))
        .and_then(Value::as_str);
    match (err_type, err_code) {
        (_, Some("rate_limit_exceeded" | "usage_limit_reached")) => 429,
        (_, Some("invalid_api_key" | "token_expired")) | (Some("authentication_error"), _) => 401,
        (Some("permission_error"), _) => 403,
        (Some("invalid_request_error"), _) => 400,
        (_, Some("server_error" | "overloaded")) | (Some("server_error"), _) => 503,
        _ => 502,
    }
}

impl Frames {
    pub async fn provider(
        &mut self,
        s: &Session,
        event: &mut Value,
        down: &mut WebSocket,
    ) -> Result<(), Failure> {
        let lane = lane(event)?.to_owned();
        let kind = event["type"]
            .as_str()
            .ok_or(Failure::upstream())?
            .to_owned();
        if s.dst.provider_kind == "codex" && matches!(kind.as_str(), "error" | "response.failed") {
            let status = error_status(event);
            if matches!(status, 401 | 403 | 429 | 500..=599) {
                let _ =
                    bochi_ai_subscriptions::note_failure(&s.gateway.store, &s.dst, status, None)
                        .await;
            }
        }
        let terminal = matches!(
            kind.as_str(),
            "response.completed"
                | "response.incomplete"
                | "response.failed"
                | "response.done"
                | "error"
        );
        let Some(turn) = self.active.get_mut(&lane) else {
            // Forward idle upstream error frames to the client without closing the session.
            if kind.starts_with("response.") {
                return Err(Failure::upstream());
            }
            return down
                .send(Message::Text(event.to_string().into()))
                .await
                .map_err(|_| Failure::upstream());
        };
        turn.flight.tokens.inspect(event);
        if kind.starts_with("response.") && kind.ends_with(".delta") {
            turn.flight
                .note_first_token(Some(std::time::Instant::now()));
        }
        let status = event.pointer("/response/status").and_then(Value::as_str);
        let success = match kind.as_str() {
            "response.completed" | "response.incomplete" => true,
            "response.done" => matches!(status, Some("completed" | "incomplete")),
            _ => false,
        };
        if turn.capture.is_some() && kind == "response.output_item.done" {
            record_output_item(event, &mut turn.output_items, &mut turn.output_bytes)?;
        }
        if let Some(capture) = &turn.capture {
            if terminal && success {
                backfill_output(event, &mut turn.output_items)?;
            }
            capture.rewrite(event);
            if terminal && success {
                capture
                    .save(&event["response"])
                    .await
                    .map_err(|e| Failure::Reject(e.status(), "could not store the response"))?;
            }
        }
        let frame = Utf8Bytes::from(event.to_string());
        if !terminal {
            return deliver(down, frame, turn.flight.content(), false).await;
        }
        let mut t = self.active.remove(&lane).ok_or_else(Failure::upstream)?;
        let tokens = t.flight.tokens;
        if success
            && let Some(id) = event
                .pointer("/response/id")
                .and_then(Value::as_str)
                .filter(|id| id.len() <= 256)
        {
            if self.prior.len() >= 64 {
                self.prior.pop_front();
            }
            let input = if tokens.is_complete(s.path) {
                tokens.input as u64
            } else {
                t.input_bound
            };
            self.prior.push_back((
                id.into(),
                input.saturating_add(if tokens.is_complete(s.path) {
                    tokens.output as u64
                } else {
                    t.output_bound
                }),
            ));
        }
        if matches!(kind.as_str(), "error" | "response.failed") {
            let err_status = error_status(event);
            t.flight.status = err_status;
            // Provider rejections before generating output consume no tokens.
            let no_output = t
                .flight
                .trace
                .as_ref()
                .is_some_and(|tr| tr.first_token.is_none())
                && tokens.input == 0
                && tokens.output == 0;
            if kind == "error"
                && ((400..500).contains(&err_status)
                    || (s.realtime && event["status"].is_null() && err_status != 503 && no_output))
            {
                t.flight.dispatched = false;
            }
        }
        let outcome = if success {
            "Succeeded"
        } else {
            "Stream interrupted"
        };
        let mut trace = t.flight.settle_before_delivery(outcome).await;
        let capture = trace.as_mut().and_then(|trace| trace.content.as_mut());
        let sent = deliver(down, frame, capture, true).await;
        if let Some(mut trace) = trace
            && let Some(log) = trace.content.take()
        {
            log.save(&trace, t.flight.status, outcome).await;
        }
        sent
    }
}

pub(super) fn record_output_item(
    event: &Value,
    items: &mut std::collections::BTreeMap<u64, Value>,
    bytes: &mut usize,
) -> Result<(), Failure> {
    let index = event["output_index"]
        .as_u64()
        .filter(|n| *n < MAX_OUTPUT_ITEMS as u64)
        .ok_or_else(Failure::upstream)?;
    let item = event
        .get("item")
        .filter(|v| v.is_object())
        .ok_or_else(Failure::upstream)?;
    *bytes = bytes.saturating_add(crate::body::json_byte_len(item) as usize);
    if *bytes > bochi_ai_continuations::MAX_BYTES || items.insert(index, item.clone()).is_some() {
        return Err(Failure::upstream());
    }
    Ok(())
}

pub(super) fn backfill_output(
    event: &mut Value,
    items: &mut std::collections::BTreeMap<u64, Value>,
) -> Result<(), Failure> {
    if !items.is_empty()
        && event["response"]["output"]
            .as_array()
            .is_none_or(Vec::is_empty)
    {
        if items.keys().copied().ne(0..items.len() as u64) {
            return Err(Failure::upstream());
        }
        event["response"]["output"] = Value::Array(std::mem::take(items).into_values().collect());
    }
    Ok(())
}

async fn deliver(
    down: &mut WebSocket,
    frame: Utf8Bytes,
    capture: Option<&mut Exchange>,
    terminal: bool,
) -> Result<(), Failure> {
    let sent = down.send(Message::Text(frame.clone())).await;
    if let Some(log) = capture {
        if sent.is_ok() {
            log.response.append_frame(frame.as_bytes()).await;
            log.response_complete = terminal;
        } else {
            log.response.truncated = true;
            log.response
                .note
                .get_or_insert("Client disconnected before frame delivery");
        }
    }
    sent.map_err(|_| Failure::upstream())
}
