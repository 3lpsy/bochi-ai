use super::{Buffer, buffer::Stream, sanitize, secrets::Secrets};
use crate::{Gateway, observation::Trace};
use axum::http::HeaderMap;
use bochi_ai_access::KeyAccess;
use bochi_ai_record_store::RecordStore;
use bochi_ai_request_logs::{CaptureContent, CaptureMeta, CapturePolicy};
use bochi_ai_subscriptions::Destination;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use std::io;

pub(crate) struct Exchange {
    policy: CapturePolicy,
    _slot: tokio::sync::OwnedSemaphorePermit,
    user: Option<String>,
    secrets: Secrets,
    pub request: Buffer,
    pub response: Buffer,
    pub response_complete: bool,
}
impl Exchange {
    pub async fn start(
        g: &Gateway,
        model: &ModelDeploymentConfigData,
        key: &KeyAccess,
        headers: &HeaderMap,
        path: &str,
        request_id: &str,
    ) -> Option<Self> {
        if model
            .resource_team
            .as_ref()
            .is_some_and(|owner| owner != &key.team_id)
        {
            return None;
        }
        let policy = match bochi_ai_request_logs::policy(&g.store, model).await {
            Ok(policy) => policy?,
            Err(_) => {
                tracing::error!(%request_id, "request logging settings unavailable");
                return None;
            }
        };
        let Some(slot) = g.capture_work.try_slot() else {
            tracing::warn!(%request_id, "capture capacity saturated; skipping capture");
            return None;
        };
        let mut exchange = Self {
            policy,
            _slot: slot,
            user: key.user_id.clone(),
            secrets: Secrets::caller(headers),
            request: Buffer::new(g.store.directory()),
            response: Buffer::new(g.store.directory()),
            response_complete: false,
        };
        if path
            .split('/')
            .any(|p| matches!(p, "client_secrets" | "credentials" | "webhook_endpoints"))
            || matches!(
                path,
                "/v1/realtime/sessions"
                    | "/v1/realtime/transcription_sessions"
                    | "/v1/chatkit/sessions"
                    | "/v1/live/sessions"
            )
        {
            exchange.request.omit("Credential management operation");
            exchange.response.omit("Credential management operation");
        }
        Some(exchange)
    }

    pub fn destination(&mut self, dst: &Destination) {
        for value in [&dst.token, &dst.account_id].into_iter().flatten() {
            self.secrets.add(value.as_bytes());
        }
    }

    pub async fn save(mut self, trace: &Trace, status: u16, outcome: &str) {
        let interrupted = !self.response_complete
            && matches!(
                outcome,
                "Interrupted" | "Stream interrupted" | "Upstream timeout"
            );
        if interrupted {
            self.response.truncated = true;
            self.response
                .note
                .get_or_insert("Response interrupted before completion");
        }
        let context = Context {
            request: trace.request.clone(),
            team: trace.team.clone(),
            key: trace.key.clone(),
            model: trace.alias.clone(),
            path: trace.path.clone(),
            session: trace.session_id.clone(),
            status,
        };
        let store = trace.gateway.store.clone();
        let unit = Unit::new(Operation::RequestCapture).with_team(&trace.team);
        trace.gateway.capture_work.submit(unit.run(async move {
            self.persist(store, context).await;
        }));
    }

    async fn persist(mut self, store: RecordStore, context: Context) {
        let directory = store.directory().to_owned();
        let request = self.request.reader().await;
        let response = self.response.reader().await;
        let request_partial = self.request.truncated;
        let response_partial = self.response.truncated;
        let checked = tokio::task::spawn_blocking(move || {
            let check = |r: io::Result<Stream>, partial| {
                r.and_then(|r| sanitize::check(r, &self.secrets, partial, &directory))
            };
            (
                check(request, request_partial),
                check(response, response_partial),
            )
        })
        .await;
        let (request, response) = checked.unwrap_or_else(|_| {
            (
                Err(io::Error::other("capture worker failed")),
                Err(io::Error::other("capture worker failed")),
            )
        });
        let request = checked_body(request, &mut self.request.note);
        let response = checked_body(response, &mut self.response.note);
        let meta = || CaptureMeta {
            request_id: &context.request,
            team: &context.team,
            key: &context.key,
            model: &context.model,
            path: &context.path,
            user_id: self.user.as_deref(),
            session_id: context.session.as_deref(),
            status: context.status,
        };
        let content = CaptureContent {
            request,
            response,
            request_truncated: request_partial,
            response_truncated: response_partial,
            request_note: self.request.note.map(str::to_owned),
            response_note: self.response.note.map(str::to_owned),
        };
        if bochi_ai_request_logs::save(&store, self.policy, meta(), content)
            .await
            .is_err()
        {
            tracing::error!(request_id=%context.request, "request payload storage unavailable");
            let failure = CaptureContent {
                request: Box::new(io::empty()),
                response: Box::new(io::empty()),
                request_note: Some("Capture storage failed".into()),
                response_note: Some("Capture storage failed".into()),
                request_truncated: true,
                response_truncated: true,
            };
            if bochi_ai_request_logs::save(&store, self.policy, meta(), failure)
                .await
                .is_err()
            {
                tracing::error!(request_id=%context.request,"could not persist capture failure record");
            }
        }
    }
}
struct Context {
    request: String,
    team: String,
    key: String,
    model: String,
    path: String,
    session: Option<String>,
    status: u16,
}
fn checked_body(result: io::Result<sanitize::Checked>, note: &mut Option<&'static str>) -> Stream {
    match result {
        Ok(sanitize::Checked::Safe(reader)) => reader,
        Ok(sanitize::Checked::Sensitive) => {
            *note = Some("Encoded or fragmented credential in body");
            Box::new(io::empty())
        }
        Err(_) => {
            *note = Some("Temporary capture storage or credential check failed");
            Box::new(io::empty())
        }
    }
}
