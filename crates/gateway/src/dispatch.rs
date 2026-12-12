use super::{
    billing::{Billing, MissingPrice, billing},
    body::Payload,
    error::{Failure, Rejection},
    models,
    observation::{InFlight, Tokens, Trace, price},
    state::Gateway,
};
use axum::{
    body::Body,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::Response,
};
use bochi_ai_access::KeyAccess;
use bochi_ai_subscriptions::resolve;
use bochi_ai_trace_context::Carried;
use std::time::Instant;

pub async fn dispatch(
    g: Gateway,
    key: KeyAccess,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
    forced: Option<String>,
) -> Result<Response, Failure> {
    let path = uri.path();
    if bochi_ai_route_catalog::operation(method.as_str(), path).is_none() {
        return Err(Failure::Reject(
            StatusCode::NOT_FOUND,
            "unknown gateway operation",
        ));
    }
    if path.starts_with("/v1/organization/") {
        return Err(Failure::Reject(
            StatusCode::FORBIDDEN,
            "organization operations require gateway administration",
        ));
    }
    // Check model ACL and team capacity before buffering up to 64 MiB.
    if let Some(early) = models::early_alias(forced.as_deref(), &headers, path)?
        && !bochi_ai_guards::is_model_allowed(&key.allowed_models, &early)
    {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    let policy = models::policy(&g, &key).await?;
    g.limits.check_capacity(&key.team_id, &policy)?;
    let (payload, original) = Payload::read(body, &headers).await?;
    if method == Method::POST {
        payload.validate_media(path)?;
    }
    let alias = models::select_alias(forced, &payload, &headers, path, &key)?;
    if !bochi_ai_guards::is_model_allowed(&key.allowed_models, &alias) {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    let model = models::get_model(&g, &alias).await?;
    let id = format!(
        "req_{}_{:x}",
        chrono::Utc::now().timestamp_millis(),
        uuid::Uuid::new_v4().as_u128()
    );
    let session_id = bochi_ai_extractors::session_id(&headers);
    let client = bochi_ai_extractors::client_name(&headers);
    let content = crate::capture::Exchange::start(&g, &model, &key, &headers, path, &id).await;
    let trace = Trace {
        _lifetime: g.capture_work.ticket(),
        content,
        gateway: g.clone(),
        request: id,
        key: key.key_id.clone(),
        team: key.team_id.clone(),
        session_id,
        alias: alias.clone(),
        path: path.to_owned(),
        start: Instant::now(),
        account: String::new(),
        decisions: Vec::new(),
        model: model.clone(),
        estimate: 0,
        metered: false,
        reserved: false,
        upstream_model: model.upstream_model.clone(),
        plan: false,
        client,
        first_token: None,
        parent: Carried::current(),
    };
    let mut flight = InFlight {
        trace: Some(trace),
        tokens: Tokens::default(),
        status: 503,
        dispatched: false,
        permit: None,
        upstream: None,
    };
    if let Some(log) = flight.content() {
        log.request.append(&original).await;
    }
    drop(original);
    let outgoing = super::forward::Outgoing {
        method,
        uri,
        headers,
        payload,
        explicit_limit: false,
        capture: None,
    };
    match admit(&g, &key, policy, outgoing, &mut flight).await {
        Ok(reply) => {
            Ok(super::response::relay(reply.response, flight, reply.mode, reply.capture).await)
        }
        Err(error) => {
            flight.status = error.error.status().as_u16();
            if let Some(log) = flight.content() {
                if error.outcome == "Input denied" {
                    log.request.omit("Request rejected by the credential guard");
                }
                log.response
                    .append(error.error.body().to_string().as_bytes())
                    .await;
            }
            flight.finish(error.outcome).await;
            Err(error.error)
        }
    }
}

async fn admit(
    g: &Gateway,
    key: &KeyAccess,
    policy: bochi_ai_wire_policy::TeamPolicyConfigData,
    mut outgoing: super::forward::Outgoing,
    flight: &mut InFlight,
) -> Result<super::forward::UpstreamReply, Rejection> {
    let trace = flight.trace.as_ref().unwrap();
    let model = trace.model.clone();
    let alias = trace.alias.clone();
    let path = outgoing.uri.path();
    let payload = &mut outgoing.payload;
    if model
        .resource_team
        .as_ref()
        .is_some_and(|v| v != &key.team_id)
    {
        return Err(Rejection::new(
            bochi_ai_access::AccessError::Forbidden,
            "Model denied",
        ));
    }
    let capture = if path == "/v1/responses"
        && outgoing.method == Method::POST
        && let Payload::Json(request) = &mut *payload
    {
        bochi_ai_continuations::prepare(
            &g.store,
            &key.team_id,
            &key.key_id,
            &alias,
            request,
            model.resource_team.is_some(),
            &mut flight.trace.as_mut().unwrap().session_id,
        )
        .await
        .map_err(|e| Failure::Reject(e.status(), "stored response unavailable or invalid"))?
    } else {
        None
    };
    if model.resource_team.is_none()
        && (outgoing.method != Method::POST
            || !bochi_ai_route_catalog::is_inference(path)
            || payload.is_remote_state_required()
            || outgoing
                .uri
                .query()
                .is_some_and(crate::remote_resources::is_remote_resource_query))
    {
        return Err(Rejection::new(
            Failure::Reject(
                StatusCode::FORBIDDEN,
                "upstream resources require a team-dedicated deployment",
            ),
            "Resource access denied",
        ));
    }
    if policy.guard_credentials && payload.is_credential_exposed() {
        let error = Failure::Reject(
            StatusCode::UNPROCESSABLE_ENTITY,
            "input guardrail rejected request",
        );
        return Err(Rejection::new(error, "Input denied"));
    }
    let explicit_limit = matches!(
        &*payload,
        Payload::Json(v)
            if ["max_tokens", "max_completion_tokens", "max_output_tokens"]
                .iter()
                .any(|k| v.get(k).is_some_and(|val| !val.is_null()))
    );
    let input_bound = payload.input_bound(path, model.max_input_tokens);
    let output = payload.prepare(path, &model)?;
    let rate_tokens = if bochi_ai_route_catalog::is_inference(path) {
        input_bound.saturating_add(output)
    } else {
        0
    };
    match g.limits.admit(&key.team_id, &policy, rate_tokens) {
        Ok(p) => flight.permit = Some(p),
        Err(e) => {
            return Err(Rejection::new(e, "Rate limited"));
        }
    }
    let affinity = flight
        .trace
        .as_ref()
        .and_then(|t| t.session_id.as_deref())
        .map(|id| format!("{}:{id}", key.key_id));
    let mut dst = match resolve(
        &g.store,
        &model.target,
        &model.upstream_model,
        affinity.as_deref(),
    )
    .await
    {
        Ok(dst) => dst,
        Err(error) => {
            if let bochi_ai_subscriptions::SubscriptionError::Exhausted(decisions) = error
                && let Some(trace) = flight.trace.as_mut()
            {
                trace.decisions = decisions;
            }
            return Err(Rejection::new(
                Failure::Reject(StatusCode::SERVICE_UNAVAILABLE, "no eligible upstream"),
                "No eligible upstream",
            ));
        }
    };
    let priced = model.request_micros != 0
        || model.input_micros_per_million != 0
        || model.output_micros_per_million != 0;
    let charge = match billing(dst.metered, &mut dst.fallback, priced, policy.allow_hosted) {
        Ok(charge) => charge,
        Err(MissingPrice) => {
            let error = Failure::invalid("configure pricing for the metered deployment");
            return Err(Rejection::new(error, "Missing price"));
        }
    };
    let estimate = if charge == Billing::Free {
        0
    } else {
        price(&model, input_bound, output)
    };
    let request = flight.trace.as_ref().unwrap().request.clone();
    // Plan traffic holds nothing: a retry must raise the hold to the estimate before it may
    // select the metered fallback.
    let upfront = charge.upfront(estimate);
    if let Err(e) = g.access.reserve(key, &alias, &request, upfront).await {
        let error = Failure::from(e);
        return Err(Rejection::new(error, "Reservation denied"));
    }
    flight.trace.as_mut().unwrap().reserved = true;
    outgoing.explicit_limit = explicit_limit;
    outgoing.capture = capture;
    let hold = super::forward::Hold { key, estimate };
    super::forward::send(g, outgoing, dst, policy, affinity.as_deref(), flight, hold).await
}
