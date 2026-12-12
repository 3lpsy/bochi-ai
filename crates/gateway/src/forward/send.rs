use super::headers::{attach_compatible, is_retryable_status, merge_headers};
use super::send_attempt;
use crate::{
    Gateway,
    body::Payload,
    error::{Failure, Rejection},
    observation::InFlight,
    upstream::upstream_url,
};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use bochi_ai_subscriptions::{Destination, note_failure, resolve};
use bochi_ai_wire_meta::is_valid_id;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_policy::TeamPolicyConfigData;

pub(crate) struct Outgoing {
    pub method: Method,
    pub uri: Uri,
    pub headers: HeaderMap,
    pub payload: Payload,
    pub explicit_limit: bool,
    pub capture: Option<bochi_ai_continuations::Capture>,
}

/// The key and full metered estimate a request must hold before a metered destination serves it.
pub(crate) struct Hold<'a> {
    pub key: &'a bochi_ai_access::KeyAccess,
    pub estimate: i64,
}

pub(crate) struct UpstreamReply {
    pub response: reqwest::Response,
    pub mode: Option<bochi_ai_adapters::Reply>,
    pub capture: Option<bochi_ai_continuations::Capture>,
}

#[allow(clippy::too_many_arguments)]
async fn try_failover(
    g: &Gateway,
    model: &ModelDeploymentConfigData,
    dst: &Destination,
    admitted_fallback: Option<&str>,
    affinity: Option<&str>,
    flight: &mut InFlight,
    hold: &Hold<'_>,
    reason: String,
) -> Result<Option<Destination>, Rejection> {
    let Ok(next) = resolve(&g.store, &model.target, &model.upstream_model, affinity).await else {
        return Ok(None);
    };
    if (next.metered && admitted_fallback != Some(next.provider_id()))
        || (next.account == dst.account && next.provider_id() == dst.provider_id())
    {
        return Ok(None);
    }
    let trace = flight.trace.as_mut().unwrap();
    trace.decisions.push(reason);
    // The plan attempt held nothing; the fallback may spend only what the budgets hold.
    if next.metered
        && let Err(error) = g
            .access
            .raise(hold.key, &trace.alias, &trace.request, hold.estimate)
            .await
    {
        trace.decisions.push(format!(
            "{}: metered fallback skipped, the budget cannot hold its estimate",
            next.account
        ));
        return Err(Rejection::new(Failure::from(error), "Reservation denied"));
    }
    flight.dispatched = false;
    Ok(Some(next))
}

pub(crate) async fn send(
    g: &Gateway,
    request: Outgoing,
    mut dst: Destination,
    policy: TeamPolicyConfigData,
    affinity: Option<&str>,
    flight: &mut InFlight,
    hold: Hold<'_>,
) -> Result<UpstreamReply, Rejection> {
    let Outgoing {
        method,
        uri,
        headers,
        payload,
        explicit_limit,
        capture,
    } = request;
    let path = uri.path();
    let model = flight.trace.as_ref().unwrap().model.clone();
    let admitted_fallback = dst.fallback.clone();
    let mut attempt = 0;
    loop {
        if dst.is_metered_fallback() && !policy.allow_hosted {
            let error = Failure::Reject(
                StatusCode::FORBIDDEN,
                "team policy disallows metered fallback",
            );
            return Err(Rejection::new(error, "Fallback denied"));
        }
        let trace = flight.trace.as_mut().unwrap();
        g.ensure_destination_access(&dst, &model, &trace.team)
            .await
            .map_err(|err| Rejection::new(err, "Provider access denied"))?;
        if let Some(log) = &mut trace.content {
            log.destination(&dst);
        }
        trace.account = dst.account.clone();
        trace.decisions.extend(dst.decisions.clone());
        trace.estimate = hold.estimate;
        trace.metered = dst.metered;
        trace.plan = dst.is_subscription();
        trace.upstream_model = dst.upstream_model.clone();
        let mut provider_path = path.to_owned();
        if let Some((_, action)) = path
            .strip_prefix("/v1beta/models/")
            .and_then(|v| v.rsplit_once(':'))
        {
            if !is_valid_id(&model.upstream_model) {
                return Err(Failure::invalid("invalid native model name").into());
            }
            provider_path = format!("/v1beta/models/{}:{action}", model.upstream_model)
        }
        let mut adapted = None;
        if dst.provider_kind != "compatible" {
            let Payload::Json(ref value) = payload else {
                return Err(Failure::invalid("subscription endpoint requires JSON").into());
            };
            let mut native = value.clone();
            if dst.provider_kind == "codex"
                && !explicit_limit
                && let Some(obj) = native.as_object_mut()
            {
                for k in ["max_output_tokens", "max_tokens", "max_completion_tokens"] {
                    obj.remove(k);
                }
            }
            let prepared = bochi_ai_adapters::prepare(
                &dst.provider_kind,
                path,
                native,
                &model.upstream_model,
                dst.account_id.as_deref(),
            )
            .map_err(|_| {
                Failure::Reject(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "unsupported subscription operation or input",
                )
            })?;
            provider_path = prepared.path.clone();
            adapted = Some(prepared);
        }
        let url = upstream_url(
            &dst,
            &provider_path,
            adapted.as_ref().and_then(|p| p.query).or(uri.query()),
        )?;
        let peer = super::attempt::peer(&url);
        let mut send = g
            .client
            .request(method.clone(), url)
            .timeout(std::time::Duration::from_secs(model.timeout_seconds.into()));
        if let Some(token) = &dst.token {
            send = if dst.auth_header == "authorization" {
                send.bearer_auth(token)
            } else {
                send.header(dst.auth_header, token)
            }
        }
        if let Some(account) = dst
            .account_id
            .as_ref()
            .filter(|_| dst.provider_kind == "codex")
        {
            send = send.header("chatgpt-account-id", account)
        }
        let adapter_headers = adapted.as_ref().map_or(&[][..], |p| p.headers.as_slice());
        for (name, value) in &merge_headers(&headers, adapter_headers) {
            send = send.header(name, value);
        }
        // Request uncompressed responses so token and SSE inspection can read the wire bytes.
        send = send.header("accept-encoding", "identity");
        let reply_mode = adapted.as_ref().map(|p| p.reply);
        send = if let Some(p) = adapted {
            send.json(&p.body)
        } else {
            attach_compatible(&payload, path, send)
        };
        flight.dispatched = true;
        let subscription = dst.is_subscription();
        let (kind, model_name) = (&dst.provider_kind, &dst.upstream_model);
        let (unit, sent) =
            send_attempt(send, kind, model_name, path, &provider_path, peer, attempt).await;
        let reply = match sent {
            Ok(resp) => resp,
            Err(error) => {
                unit.finish(Some("upstream connection failed"));
                if subscription {
                    let code = if error.is_timeout() { 504 } else { 503 };
                    let _ = note_failure(&g.store, &dst, code, None).await;
                    if attempt < policy.retries
                        && !error.is_builder()
                        && let Some(next) = try_failover(
                            g,
                            &model,
                            &dst,
                            admitted_fallback.as_deref(),
                            affinity,
                            flight,
                            &hold,
                            format!("{}: upstream connection failed", dst.account),
                        )
                        .await?
                    {
                        dst = next;
                        attempt += 1;
                        continue;
                    }
                }
                flight.dispatched = !(error.is_connect() || error.is_builder());
                return Err(Rejection::new(
                    Failure::upstream(),
                    "Upstream connection failed",
                ));
            }
        };
        let status = reply.status();
        if subscription && !status.is_success() {
            let delay = reply
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.parse().ok());
            let _ = note_failure(&g.store, &dst, status.as_u16(), delay).await;
        }
        let is_retryable = is_retryable_status(status.as_u16());
        let next = if subscription && attempt < policy.retries && is_retryable {
            let reason = format!("{}: upstream returned {}", dst.account, status.as_u16());
            let failover = try_failover(
                g,
                &model,
                &dst,
                admitted_fallback.as_deref(),
                affinity,
                flight,
                &hold,
                reason,
            );
            match failover.await {
                Ok(next) => next,
                Err(rejected) => {
                    unit.finish(Some("upstream answered with a retryable status"));
                    return Err(rejected);
                }
            }
        } else {
            None
        };
        if let Some(next) = next {
            unit.finish(Some("upstream answered with a retryable status"));
            dst = next;
            attempt += 1;
            continue;
        }
        flight.upstream = Some(unit);
        return Ok(UpstreamReply {
            response: reply,
            mode: reply_mode,
            capture,
        });
    }
}
