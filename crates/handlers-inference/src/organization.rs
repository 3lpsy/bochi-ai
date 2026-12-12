use axum::{
    body::{Body, to_bytes},
    extract::{OriginalUri, State},
    http::{HeaderValue, Request, StatusCode, header},
    response::Response,
};
use bochi_ai_gateway::{Failure, Gateway, MAX_BODY, upstream_url};
use bochi_ai_subscriptions::resolve;
use bochi_ai_trace_context::{Operation, Unit, note_status};
use futures_util::StreamExt;

pub async fn forward(
    State((g, provider)): State<(Gateway, Option<String>)>,
    OriginalUri(uri): OriginalUri,
    req: Request<Body>,
) -> Result<Response, Failure> {
    let (parts, body) = req.into_parts();
    if bochi_ai_route_catalog::operation(parts.method.as_str(), uri.path()).is_none() {
        return Err(Failure::Reject(
            StatusCode::NOT_FOUND,
            "unknown organization operation",
        ));
    }
    let id = provider.ok_or(Failure::Reject(
        StatusCode::SERVICE_UNAVAILABLE,
        "configure the organization provider first",
    ))?;
    let dst = resolve(g.store(), &format!("provider:{id}"), "", None)
        .await
        .map_err(|_| Failure::upstream())?;
    let token = dst.token.as_ref().ok_or(Failure::upstream())?;
    let url = upstream_url(&dst, uri.path(), uri.query())?;
    let mut send = g.provider_client().request(parts.method, url);
    send = if dst.auth_header == "authorization" {
        send.bearer_auth(token)
    } else {
        send.header(dst.auth_header, token)
    };
    if let Some(content) = parts.headers.get("content-type") {
        send = send.header("content-type", content)
    }
    let bytes = to_bytes(body, MAX_BODY)
        .await
        .map_err(|_| Failure::Reject(StatusCode::PAYLOAD_TOO_LARGE, "request too large"))?;
    // The call's span lasts as long as its body streams; a body the client drops is cancelled.
    let unit = Unit::new(Operation::ProviderOrganization)
        .with_destination(&dst.provider_kind)
        .open();
    let sent = unit.within(async {
        let reply = send.body(bytes).send().await;
        if let Ok(reply) = &reply {
            note_status(reply.status().as_u16());
        }
        reply
    });
    let upstream = match sent.await {
        Ok(upstream) => upstream,
        Err(_) => {
            unit.finish(Some("upstream connection failed"));
            return Err(Failure::upstream());
        }
    };
    let status = upstream.status();
    let mime = upstream.headers().get("content-type").cloned();
    let mut chunks = upstream.bytes_stream();
    let body = async_stream::stream! {
        let mut unit = Some(unit);
        while let Some(chunk) = chunks.next().await {
            match chunk {
                Ok(bytes) => yield Ok(bytes),
                Err(_) => {
                    if let Some(unit) = unit.take() {
                        unit.finish(Some("upstream disconnected"));
                    }
                    yield Err(std::io::Error::other("upstream disconnected"));
                    return;
                }
            }
        }
        if let Some(unit) = unit.take() {
            // A refusal is relayed as asked; the closing line warns of its status.
            unit.finish(None);
        }
    };
    let mut response = Response::new(Body::from_stream(body));
    *response.status_mut() = status;
    if let Some(v) = mime {
        response.headers_mut().insert("content-type", v);
    }
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'"),
    );
    Ok(response)
}
