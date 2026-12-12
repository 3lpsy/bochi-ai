use super::{
    input::{codex_frame, is_inline_request},
    realtime,
    session::Session,
};
use crate::{
    body::is_json_credential_exposed,
    error::Failure,
    external_input::{estimated_input_tokens, tool_allowance},
    limits::Permit,
    observation::{InFlight, Tokens, Trace, price},
};
use bochi_ai_access::{AccessError, KeyAccess};
use bochi_ai_trace_context::Carried;
use bochi_ai_wire_policy::TeamPolicyConfigData;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};

pub(super) struct Turn {
    pub flight: InFlight,
    pub capture: Option<bochi_ai_continuations::Capture>,
    pub output_items: BTreeMap<u64, Value>,
    pub output_bytes: usize,
    pub input_bound: u64,
    pub output_bound: u64,
    pub deadline: tokio::time::Instant,
}

impl Session {
    pub async fn admit(
        &self,
        event: &mut Value,
        raw: Option<&str>,
        prior: &VecDeque<(String, u64)>,
        staged: u64,
        concurrent_turns: usize,
    ) -> Result<Turn, Failure> {
        let (key, policy) = self.authorize().await?;
        let mut flight = self.flight(&key, event, raw).await;
        let lane = event["stream_id"].as_str().map(str::to_owned);
        let admission = self
            .prepare(
                &key,
                &policy,
                event,
                prior,
                staged,
                concurrent_turns,
                flight.trace.as_mut().unwrap(),
            )
            .await;
        match admission {
            Ok((capture, input_bound, output_bound, permit)) => {
                flight.permit = permit;
                Ok(Turn {
                    flight,
                    capture,
                    output_items: BTreeMap::new(),
                    output_bytes: 0,
                    input_bound,
                    output_bound,
                    deadline: tokio::time::Instant::now()
                        + std::time::Duration::from_secs(self.model.timeout_seconds.into()),
                })
            }
            Err(error) => {
                flight.status = error.status().as_u16();
                if let Some(log) = flight.content() {
                    if matches!(
                        &error,
                        Failure::Reject(_, "input guardrail rejected request")
                    ) {
                        log.request.omit("Request rejected by the credential guard");
                    }
                    log.response
                        .append_frame(super::relay::error_frame(&error, lane.as_deref()).as_bytes())
                        .await;
                }
                if let Some(mut trace) = flight.trace.take()
                    && let Some(log) = trace.content.take()
                {
                    log.save(&trace, flight.status, "Request rejected").await;
                }
                Err(error)
            }
        }
    }

    async fn flight(&self, key: &KeyAccess, event: &Value, raw: Option<&str>) -> InFlight {
        let request = format!(
            "req_{}_{}",
            chrono::Utc::now().timestamp_millis(),
            uuid::Uuid::new_v4()
        );
        let mut decisions = self.dst.decisions.clone();
        decisions.push("WebSocket account pinned".into());
        let mut content = crate::capture::Exchange::start(
            &self.gateway,
            &self.model,
            key,
            &self.auth,
            self.path,
            &request,
        )
        .await;
        if let Some(log) = &mut content {
            log.destination(&self.dst);
            match raw {
                Some(wire) => log.request.append_frame(wire.as_bytes()).await,
                None => log.request.append_frame(event.to_string().as_bytes()).await,
            }
        }
        let trace = Trace {
            _lifetime: self.gateway.capture_work.ticket(),
            content,
            gateway: self.gateway.clone(),
            request,
            key: key.key_id.clone(),
            team: key.team_id.clone(),
            alias: self.alias.clone(),
            path: self.path.into(),
            session_id: self.session_id.clone(),
            start: Instant::now(),
            account: self.dst.account.clone(),
            decisions,
            model: self.model.clone(),
            estimate: 0,
            reserved: false,
            metered: self.dst.metered,
            upstream_model: self.dst.upstream_model.clone(),
            plan: self.dst.is_subscription(),
            client: self.client.clone(),
            first_token: None,
            parent: Carried::current(),
        };
        InFlight {
            trace: Some(trace),
            status: 101,
            tokens: Tokens::default(),
            dispatched: false,
            permit: None,
            upstream: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn prepare(
        &self,
        key: &KeyAccess,
        policy: &TeamPolicyConfigData,
        event: &mut Value,
        prior: &VecDeque<(String, u64)>,
        staged: u64,
        concurrent_turns: usize,
        trace: &mut Trace,
    ) -> Result<
        (
            Option<bochi_ai_continuations::Capture>,
            u64,
            u64,
            Option<Permit>,
        ),
        Failure,
    > {
        if policy.guard_credentials && is_json_credential_exposed(event) {
            return Err(Failure::invalid("input guardrail rejected request"));
        }
        let mut history = None;
        let mut carried = staged;
        let v = if self.realtime {
            if event.get("response").is_none_or(Value::is_null) {
                event["response"] = json!({});
            }
            realtime::manual(&mut event["response"], self.dst.metered)?;
            &mut event["response"]
        } else {
            if event.get("model").is_some_and(|v| v != &self.alias) {
                return Err(Failure::invalid("model is pinned to this socket"));
            }
            event["model"] = json!(self.model.upstream_model);
            let saved = event["previous_response_id"]
                .as_str()
                .filter(|id| bochi_ai_continuations::is_local_id(id))
                .is_some();
            if saved || event["store"] == true {
                history = bochi_ai_continuations::prepare(
                    &self.gateway.store,
                    &key.team_id,
                    &key.key_id,
                    &self.alias,
                    event,
                    self.model.resource_team.is_some(),
                    &mut trace.session_id,
                )
                .await
                .map_err(|e| Failure::Reject(e.status(), "stored response unavailable"))?;
            }
            let obj = event
                .as_object_mut()
                .ok_or(Failure::invalid("invalid response event"))?;
            let prev = obj.remove("previous_response_id").filter(|v| !v.is_null());
            if let Some(id) = prev.as_ref() {
                let id = id
                    .as_str()
                    .ok_or(Failure::invalid("invalid previous response"))?;
                carried = prior
                    .iter()
                    .find(|(p, _)| p == id)
                    .map(|(_, n)| *n)
                    .ok_or(Failure::invalid("previous response is not on this socket"))?;
            }
            if self.dst.metered && !is_inline_request(event) {
                return Err(Failure::invalid(
                    "metered WebSocket Responses require inline input and client-executed tools",
                ));
            }
            if self.model.resource_team.is_none()
                && crate::remote_resources::is_remote_state_required(event)
            {
                return Err(AccessError::Forbidden.into());
            }
            if self.model.resource_team.is_none() {
                event["store"] = json!(false)
            }
            if let Some(p) = prev {
                event["previous_response_id"] = p
            }
            event
        };
        let max = u64::from(self.model.max_output_tokens).min(if self.realtime {
            4096
        } else {
            u64::MAX
        });
        let output = parse_output_limit(v.get("max_output_tokens"), max, self.realtime)?;
        if self.dst.provider_kind == "codex" {
            if v.get("max_output_tokens").is_some_and(|val| !val.is_null()) {
                return Err(Failure::invalid(
                    "Codex subscription does not accept an output token cap",
                ));
            }
            if let Some(obj) = v.as_object_mut() {
                obj.remove("max_output_tokens");
            }
            codex_frame(v, &self.model.upstream_model)?;
        } else {
            v["max_output_tokens"] = json!(output)
        }
        let max_input = u64::from(self.model.max_input_tokens);
        // Clamp estimated input tokens to the model limit; upstream enforces exact token counts.
        let input = carried
            .saturating_add(estimated_input_tokens(v))
            .saturating_add(tool_allowance(v))
            .saturating_add(32)
            .min(max_input);
        let tokens = input.saturating_add(output);
        let permit = if concurrent_turns == 0 {
            self.gateway
                .limits
                .check_rate(&key.team_id, policy, tokens)?;
            None
        } else {
            Some(self.gateway.limits.admit(&key.team_id, policy, tokens)?)
        };
        let estimate = if self.dst.metered {
            price(&self.model, max_input, output)
        } else {
            0
        };
        self.gateway
            .access
            .reserve(key, &self.alias, &trace.request, estimate)
            .await?;
        trace.estimate = estimate;
        trace.reserved = true;
        Ok((history, input, output, permit))
    }
}

pub(super) fn parse_output_limit(
    value: Option<&Value>,
    max: u64,
    realtime: bool,
) -> Result<u64, Failure> {
    match value {
        None | Some(Value::Null) => Some(max),
        Some(Value::String(s)) if realtime && s == "inf" => Some(max),
        Some(v) => v.as_u64(),
    }
    .filter(|n| *n > 0 && *n <= max)
    .ok_or(Failure::invalid("invalid output token limit"))
}
