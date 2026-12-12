use super::{connect::Peer, realtime, session::Session, turn::Turn};
use crate::error::Failure;
use axum::{extract::ws::Utf8Bytes, http::StatusCode};
use futures_util::SinkExt;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use tokio_tungstenite::tungstenite::Message;

pub(super) struct Frames {
    pub(super) active: HashMap<String, Turn>,
    lanes: HashSet<String>,
    pub(super) prior: VecDeque<(String, u64)>,
    staged: u64,
    pending_input: crate::capture::Buffer,
}
pub(super) fn lane(v: &Value) -> Result<&str, Failure> {
    match v.get("stream_id") {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(s))
            if (1..=256).contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')) =>
        {
            Ok(s)
        }
        _ => Err(Failure::invalid("invalid WebSocket stream ID")),
    }
}
impl Frames {
    pub fn new(s: &Session) -> Self {
        Self {
            active: Default::default(),
            lanes: Default::default(),
            prior: Default::default(),
            staged: 0,
            pending_input: crate::capture::Buffer::new(s.gateway.store.directory()),
        }
    }
    pub fn deadline(&self) -> Option<tokio::time::Instant> {
        self.active.values().map(|t| t.deadline).min()
    }
    pub async fn timeout(&mut self, error_frame: &str) {
        let now = tokio::time::Instant::now();
        for (_, mut turn) in self.active.drain() {
            let timed_out = turn.deadline <= now;
            if timed_out {
                turn.flight.status = 504;
                if let Some(log) = turn.flight.content() {
                    log.response.append_frame(error_frame.as_bytes()).await;
                }
            }
            turn.flight
                .finish(if timed_out {
                    "Upstream timeout"
                } else {
                    "Stream interrupted"
                })
                .await;
        }
    }

    pub async fn client(
        &mut self,
        s: &Session,
        mut event: Value,
        raw: Option<Utf8Bytes>,
        up: &mut Peer,
    ) -> Result<(), Failure> {
        let lane = lane(&event)?.to_owned();
        let kind = event["type"]
            .as_str()
            .ok_or(Failure::invalid("expected a typed event"))?;
        if kind == "response.create" {
            if (s.realtime || s.dst.provider_kind == "codex") && !lane.is_empty() {
                return Err(Failure::invalid("this provider uses one stream per socket"));
            }
            if self.active.contains_key(&lane) || self.active.len() >= 16 {
                return Err(Failure::Reject(
                    StatusCode::TOO_MANY_REQUESTS,
                    "stream is busy",
                ));
            }
            if !lane.is_empty() && !self.lanes.contains(&lane) && self.lanes.len() >= 32 {
                return Err(Failure::invalid("too many named streams"));
            }
            let mut turn = s
                .admit(
                    &mut event,
                    raw.as_deref(),
                    &self.prior,
                    self.staged,
                    self.active.len(),
                )
                .await?;
            let pending = std::mem::replace(
                &mut self.pending_input,
                crate::capture::Buffer::new(s.gateway.store.directory()),
            );
            if let Some(log) = turn.flight.content() {
                log.request.prepend(pending);
            }
            self.staged = 0;
            self.lanes.insert(lane.clone());
            // A write error can follow a partial send. Never replay this frame on another account.
            turn.flight.dispatched = true;
            self.active.insert(lane, turn);
            up.send(Message::Text(event.to_string().into()))
                .await
                .map_err(|_| Failure::upstream())
        } else if s.realtime {
            let (key, policy) = s.authorize().await?;
            s.gateway.limits.check_rate(&key.team_id, &policy, 0)?;
            if policy.guard_credentials && crate::body::is_json_credential_exposed(&event) {
                return Err(Failure::invalid("input guardrail rejected request"));
            }
            realtime::control(&event, s.dst.metered, !self.active.is_empty())?;
            let wire = raw.unwrap_or_else(|| event.to_string().into());
            // Count every Realtime control frame against the staged cap to bound capture memory.
            let staged = self.staged.saturating_add(wire.len() as u64);
            if staged > 4 * 1024 * 1024 {
                return Err(Failure::invalid("staged Realtime input exceeds the limit"));
            }
            self.staged = staged;
            if kind == "response.cancel" {
                if let Some(log) = self
                    .active
                    .get_mut("")
                    .and_then(|turn| turn.flight.content())
                {
                    log.request.append_frame(wire.as_bytes()).await;
                }
            } else {
                match bochi_ai_request_logs::policy(&s.gateway.store, &s.model).await {
                    Ok(Some(_)) => self.pending_input.append_frame(wire.as_bytes()).await,
                    Ok(None) => {
                        self.pending_input =
                            crate::capture::Buffer::new(s.gateway.store.directory());
                        self.pending_input.note =
                            Some("Earlier Realtime input was outside the capture period");
                    }
                    Err(_) => {
                        self.pending_input =
                            crate::capture::Buffer::new(s.gateway.store.directory());
                        self.pending_input.note =
                            Some("Capture settings unavailable for earlier Realtime input");
                        tracing::error!("Realtime input capture settings unavailable");
                    }
                }
            }
            up.send(Message::Text(wire.as_str().into()))
                .await
                .map_err(|_| Failure::upstream())
        } else {
            Err(Failure::invalid("expected response.create"))
        }
    }
}
